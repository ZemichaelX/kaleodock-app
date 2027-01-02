//! Which windows the taskbar would show, and what app each belongs to.

use std::collections::HashMap;
use std::path::PathBuf;

use windows::Win32::Foundation::{COLORREF, CloseHandle, HANDLE, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GA_ROOT, GA_ROOTOWNER, GW_OWNER, GWL_EXSTYLE, GetAncestor,
    GetClassNameW, GetLayeredWindowAttributes, GetWindow, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible,
    LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};
use windows::core::{BOOL, PWSTR, s, w};

use crate::apps::{Identity, known_aumid, shows_untitled};
use crate::outside;
use crate::win::desktop_layer::windows_over_desktop;

/// A window the taskbar would show.
#[derive(Debug, Clone)]
pub struct Found {
    pub hwnd: HWND,
    pub identity: Identity,
    /// Empty when the window has none.
    pub title: String,
    pub minimized: bool,
}

/// Program paths by process id, so each process is looked up once.
#[derive(Debug, Default)]
pub struct ProcessCache {
    by_pid: HashMap<u32, (Option<PathBuf>, Option<String>)>,
}

impl ProcessCache {
    /// Forgets processes that have no windows any more.
    pub fn retain(&mut self, alive: &[u32]) {
        self.by_pid.retain(|pid, _| alive.contains(pid));
    }

    /// Forgets a process whose last window closed: its id can be reused.
    pub fn forget(&mut self, pid: u32) {
        self.by_pid.remove(&pid);
    }

    fn lookup(&mut self, pid: u32) -> (Option<PathBuf>, Option<String>) {
        self.by_pid
            .entry(pid)
            .or_insert_with(|| process_identity(pid))
            .clone()
    }
}

/// Every window the taskbar would show, top of the z-order first. Skips the
/// windows of `own_pid` (the dock and its previews).
pub fn taskbar_windows(cache: &mut ProcessCache, own_pid: u32) -> Vec<Found> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: `collect` matches WNDENUMPROC and `handles` outlives the call.
    let _ = unsafe {
        EnumWindows(
            Some(collect),
            LPARAM(std::ptr::from_mut(&mut handles) as isize),
        )
    };
    let mut found = Vec::new();
    let mut pids = Vec::new();
    for hwnd in handles {
        super::hurry();
        if let Some((pid, window)) = read(hwnd, cache, own_pid) {
            pids.push(pid);
            found.push(window);
        }
    }
    cache.retain(&pids);
    found
}

/// Every top-level window there is now, of every program.
pub fn top_level_windows() -> Vec<HWND> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: `collect` matches WNDENUMPROC and `handles` outlives the call.
    let _ = unsafe {
        EnumWindows(
            Some(collect),
            LPARAM(std::ptr::from_mut(&mut handles) as isize),
        )
    };
    handles
}

/// Every window of another program a person sees now, top of the z-order
/// first: shown, not minimised, not cloaked, not a tool window, and not
/// the desktop or the taskbar. Peek fades these. Skips the windows of
/// `own_pid`.
pub fn seen_windows(own_pid: u32) -> Vec<HWND> {
    top_level_windows()
        .into_iter()
        .filter(|hwnd| is_seen(*hwnd, own_pid))
        .collect()
}

/// Every window of another program that is on the screen now, top of the
/// z-order first: as [`seen_windows`], and the tool windows too. Overlays
/// are tool windows more often than not (NVIDIA's, a recorder's), and
/// Windows counts them when it says an app has the screen (KD-333).
pub fn shown_windows(own_pid: u32) -> Vec<HWND> {
    top_level_windows()
        .into_iter()
        .filter(|hwnd| is_on_screen(*hwnd, own_pid))
        .collect()
}

fn is_seen(hwnd: HWND, own_pid: u32) -> bool {
    // SAFETY: plain query on a window handle; a stale handle reads 0.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    let ex = u32::try_from(ex & 0xFFFF_FFFF).unwrap_or(0);
    ex & WS_EX_TOOLWINDOW.0 == 0 && is_on_screen(hwnd, own_pid)
}

pub fn is_on_screen(hwnd: HWND, own_pid: u32) -> bool {
    // SAFETY: plain query on a window handle; a stale handle reads false.
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() || is_minimized(hwnd) || is_cloaked(hwnd) {
        return false;
    }
    let pid = window_pid(hwnd);
    pid != own_pid
        && pid != 0
        && !matches!(
            class_name(hwnd).as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
        )
}

/// Of [`seen_windows`], those that can be in the dock's way: not the ones
/// the pointer goes through. NVIDIA's overlay, Discord's and recorders keep
/// such a window over the whole screen, clear, for as long as they run.
/// Nor Windows' own panes ([`is_shell_pane`]). Nor any under the desktop, as
/// Win+D has them (KD-461).
pub fn windows_in_the_way(own_pid: u32) -> Vec<HWND> {
    let mut windows = windows_over_desktop();
    windows.retain(|hwnd| is_seen(*hwnd, own_pid));
    windows.retain(|hwnd| {
        // SAFETY: plain query on a window handle; a stale handle reads 0.
        let ex = unsafe { GetWindowLongPtrW(*hwnd, GWL_EXSTYLE) };
        u32::try_from(ex & 0xFFFF_FFFF).unwrap_or(0) & WS_EX_TRANSPARENT.0 == 0
            && !is_shell_pane(&class_name(*hwnd))
    });
    windows
}

/// Whether `hwnd` is a layered window blended at nothing: all of it is
/// clear, and there is nothing of it to be under (KD-419, the Island's
/// rule only). One that draws its own alpha per pixel can't be asked, and
/// counts as something to see.
pub fn wholly_clear(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle; a stale handle reads 0.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    if u32::try_from(ex & 0xFFFF_FFFF).unwrap_or(0) & WS_EX_LAYERED.0 == 0 {
        return false;
    }
    let mut key = COLORREF::default();
    let mut alpha = u8::MAX;
    let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS::default();
    // SAFETY: valid out-pointers for the call, which fails for a window
    // with an alpha of its own per pixel.
    let read = unsafe {
        GetLayeredWindowAttributes(
            hwnd,
            Some(&raw mut key),
            Some(&raw mut alpha),
            Some(&raw mut flags),
        )
    };
    read.is_ok() && flags.contains(LWA_ALPHA) && alpha == 0
}

/// Whether a top-level window of this class is a pane Windows opens over the
/// desktop, by the Windows key or a shortcut with it: the key brings the
/// dock in, so what it opens must not send the dock away.
/// Whether `hwnd` is one of Windows' own panes (Start, Search, Task view,
/// quick settings, Widgets) rather than an app.
pub fn is_shell_pane_window(hwnd: HWND) -> bool {
    is_shell_pane(class_name(hwnd).as_str())
}

fn is_shell_pane(class: &str) -> bool {
    matches!(
        class,
        // Start, Search, notifications, the clipboard and emoji. A Store
        // app's core window is inside its frame, never top level on screen.
        "Windows.UI.Core.CoreWindow"
            // Quick settings on Windows 11.
            | "ControlCenterWindow"
            // Task view, Alt+Tab and the snap choices, on Windows 11 and 10.
            | "XamlExplorerHostIslandWindow"
            | "MultitaskingViewFrame"
            // Widgets.
            | "WindowsDashboard"
    )
}

/// Whether a window of this class is the shell's: the desktop, a taskbar, or
/// one of Windows' own panes.
pub fn is_the_shells(class: &str) -> bool {
    matches!(
        class,
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
    ) || is_shell_pane(class)
}

/// Whether `hwnd` is a layered window with an alpha of its own for each
/// pixel: Windows has no one answer for how clear it is.
pub fn blends_by_pixel(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle; a stale handle reads 0.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    if u32::try_from(ex & 0xFFFF_FFFF).unwrap_or(0) & WS_EX_LAYERED.0 == 0 {
        return false;
    }
    // SAFETY: no answer is asked for; the call fails for a window drawn
    // with an alpha per pixel.
    unsafe { GetLayeredWindowAttributes(hwnd, None, None, None) }.is_err()
}

/// The window that shows the wallpaper: the lowest shown top-level desktop
/// window (`Progman`, or a `WorkerW` when Windows has put one behind the
/// desktop icons).
pub fn desktop_window() -> Option<HWND> {
    top_level_windows().into_iter().rev().find(|hwnd| {
        // SAFETY: plain query on a window handle; a stale handle reads false.
        unsafe { IsWindowVisible(*hwnd) }.as_bool()
            && matches!(class_name(*hwnd).as_str(), "Progman" | "WorkerW")
    })
}

/// One window, if the taskbar would show it, with its process id.
pub fn read(hwnd: HWND, cache: &mut ProcessCache, own_pid: u32) -> Option<(u32, Found)> {
    if !is_taskbar_window(hwnd) {
        return None;
    }
    let pid = window_pid(hwnd);
    if pid == own_pid || pid == 0 {
        return None;
    }
    let title = window_text(hwnd);
    let title = title.trim();
    let identity = identify(hwnd, pid, cache);
    if title.is_empty() {
        let class = class_name(hwnd);
        let has_app = class != "ApplicationFrameWindow" || app_pid(hwnd) != pid;
        if !shows_untitled(&class, identity.exe.as_deref(), has_app) {
            return None;
        }
    }
    Some((
        pid,
        Found {
            hwnd,
            identity,
            title: title.to_owned(),
            minimized: is_minimized(hwnd),
        },
    ))
}

/// Whether `hwnd` is minimised, read from Windows now. `None` when the
/// window is gone, or is no longer a top-level window (a Store app's core
/// window, once Windows moves it into the app's frame).
#[must_use]
pub fn probe(hwnd: HWND) -> Option<bool> {
    // SAFETY: plain query on a window handle; a stale handle reads false.
    let alive = unsafe { IsWindow(Some(hwnd)) }.as_bool();
    (alive && is_top_level(hwnd)).then(|| is_minimized(hwnd))
}

/// Whether `hwnd` is a top-level window that is open: shown and not
/// minimised. It may still be cloaked.
pub fn is_open(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle; a stale handle reads false.
    unsafe { IsWindowVisible(hwnd) }.as_bool() && probe(hwnd) == Some(false)
}

/// Whether `hwnd` is a top-level window: only those get a taskbar button.
/// Windows moves a Store app's core window into the app's frame without a
/// show or hide event, so this is checked, not assumed.
fn is_top_level(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle.
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    root == hwnd
}

/// Whether the window is minimised now.
#[must_use]
pub fn is_minimized(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle.
    unsafe { IsIconic(hwnd) }.as_bool()
}

/// The window Windows treats as `hwnd` for the taskbar: its root owner,
/// and for a hung app's "ghost" stand-in, the hung window it stands for.
#[must_use]
pub fn taskbar_owner(hwnd: HWND) -> HWND {
    let root = root_owner(hwnd);
    if class_name(root) == GHOST_CLASS
        && let Some(hung) = hung_window_from_ghost(root)
    {
        return root_owner(hung);
    }
    root
}

/// The class of the window Windows shows in place of one that stopped
/// answering ("(Not Responding)").
const GHOST_CLASS: &str = "Ghost";

type HungWindowFromGhostWindow = unsafe extern "system" fn(HWND) -> HWND;

/// `HungWindowFromGhostWindow` from user32: exported and documented, but
/// missing from the SDK headers the bindings come from.
fn hung_window_from_ghost(ghost: HWND) -> Option<HWND> {
    // SAFETY: user32 is loaded in every GUI process; no reference is kept.
    let user32 = unsafe { GetModuleHandleW(w!("user32.dll")) }.ok()?;
    // SAFETY: a valid module and a NUL-terminated name.
    let found = unsafe { GetProcAddress(user32, s!("HungWindowFromGhostWindow")) }?;
    // SAFETY: user32's export has this signature (HWND (HWND)).
    let call: HungWindowFromGhostWindow = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, HungWindowFromGhostWindow>(
            found,
        )
    };
    // SAFETY: plain query on a window handle.
    let hung = unsafe { call(ghost) };
    (!hung.is_invalid()).then_some(hung)
}

/// Whether the app that owns `hwnd` has stopped answering (for logs).
#[must_use]
pub fn is_hung(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle.
    unsafe { IsHungAppWindow(hwnd) }.as_bool()
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `Vec<HWND>` passed by our enumerations,
    // alive and not otherwise borrowed during the enumeration.
    let handles = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    handles.push(hwnd);
    BOOL::from(true)
}

/// The taskbar's rule: visible, not cloaked (another virtual desktop, a
/// suspended app), and either unowned and not a tool window, or marked as
/// an app window.
pub fn is_taskbar_window(hwnd: HWND) -> bool {
    // SAFETY: plain queries on a window handle; a stale handle just fails.
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() || is_cloaked(hwnd) || !is_top_level(hwnd) {
        return false;
    }
    // SAFETY: as above.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    // Extended styles live in the low 32 bits.
    let ex = u32::try_from(ex & 0xFFFF_FFFF).unwrap_or(0);
    if ex & WS_EX_APPWINDOW.0 != 0 {
        return true;
    }
    if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
        return false;
    }
    // SAFETY: as above.
    let owner = unsafe { GetWindow(hwnd, GW_OWNER) }.unwrap_or_default();
    if !owner.is_invalid() {
        return false;
    }
    !matches!(
        class_name(hwnd).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | GHOST_CLASS
        // A Store app's taskbar button is its frame (ApplicationFrameWindow);
        // its core window is on its own only while starting or suspended.
            | "Windows.UI.Core.CoreWindow"
    )
}

pub fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: `cloaked` is a valid u32 out-buffer of the size passed.
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            std::ptr::from_mut(&mut cloaked).cast(),
            4,
        )
    };
    result.is_ok() && cloaked != 0
}

/// The window the taskbar shows for `hwnd`: itself, or the window that owns
/// it (a dialog belongs to its app's window).
pub fn root_owner(hwnd: HWND) -> HWND {
    // SAFETY: plain query on a window handle.
    unsafe { GetAncestor(hwnd, GA_ROOTOWNER) }
}

pub fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: `pid` is a valid out-pointer.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    pid
}

pub fn window_text(hwnd: HWND) -> String {
    // SAFETY: plain query on a window handle.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    let Ok(len) = usize::try_from(len) else {
        return String::new();
    };
    if len == 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; len + 1];
    // SAFETY: `buffer` holds `len + 1` characters.
    let copied = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    let copied = usize::try_from(copied).unwrap_or(0).min(len);
    outside::words(String::from_utf16_lossy(&buffer[..copied]))
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    // SAFETY: `buffer` is a valid buffer of its length.
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(len).unwrap_or(0).min(buffer.len())])
}

/// Whether `hwnd` is of a process of Windows' own that holds many windows and
/// outlives them: a folder's, or a Store app's frame.
pub fn is_in_shared_process(hwnd: HWND) -> bool {
    matches!(
        class_name(hwnd).as_str(),
        "CabinetWClass" | "ApplicationFrameWindow"
    )
}

/// Whether `hwnd` is the Start menu: a core window of Start's own process.
pub fn is_start_window(hwnd: HWND) -> bool {
    is_core_window_of(hwnd, &["StartMenuExperienceHost.exe"])
}

/// Whether `hwnd` is Windows' own search (`SearchHost` on Windows 11,
/// `SearchApp` on Windows 10). On Windows 11 the search box at the top of
/// Start is its window too, so this alone doesn't say Start is closed.
pub fn is_search_window(hwnd: HWND) -> bool {
    is_core_window_of(hwnd, &["SearchHost.exe", "SearchApp.exe"])
}

/// Whether `hwnd` is one of Windows' own flyouts: quick settings with its
/// Wi-Fi list, or the notification center.
pub fn is_flyout(hwnd: HWND) -> bool {
    class_name(hwnd) == "ControlCenterWindow"
        || is_core_window_of(hwnd, &["ShellExperienceHost.exe"])
}

fn is_core_window_of(hwnd: HWND, programs: &[&str]) -> bool {
    class_name(hwnd) == "Windows.UI.Core.CoreWindow"
        && process_identity(window_pid(hwnd))
            .0
            .as_deref()
            .and_then(std::path::Path::file_name)
            .is_some_and(|name| {
                programs
                    .iter()
                    .any(|program| name.eq_ignore_ascii_case(program))
            })
}

/// Whether Start is open: its window is shown and not cloaked (Windows
/// cloaks it while closed).
pub fn is_shown(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle; a stale handle just fails.
    unsafe { IsWindowVisible(hwnd) }.as_bool() && !is_cloaked(hwnd)
}

/// What app a window belongs to: the AUMID on the window (browsers and other
/// apps set one per window), else the packaged app's AUMID, else the one
/// Windows groups the program under (File Explorer), else the program.
fn identify(hwnd: HWND, pid: u32, cache: &mut ProcessCache) -> Identity {
    // A Store app's frame window belongs to ApplicationFrameHost; the app
    // itself is the process of the core window inside it.
    let pid = if class_name(hwnd) == "ApplicationFrameWindow" {
        core_window_pid(hwnd, pid).unwrap_or(pid)
    } else {
        pid
    };
    let (exe, package_aumid) = cache.lookup(pid);
    let aumid = window_aumid(hwnd).or(package_aumid).or_else(|| {
        let windows_dir = std::env::var_os("SystemRoot")?;
        known_aumid(exe.as_deref()?, std::path::Path::new(&windows_dir)).map(str::to_owned)
    });
    Identity { aumid, exe }
}

/// The process of the app a window belongs to: the window's own, or for a
/// Store app's frame, the app inside it. A frame with no app inside gives
/// the frame's host (`ApplicationFrameHost`).
pub fn app_pid(hwnd: HWND) -> u32 {
    let pid = window_pid(hwnd);
    if class_name(hwnd) == "ApplicationFrameWindow" {
        core_window_pid(hwnd, pid).unwrap_or(pid)
    } else {
        pid
    }
}

fn core_window_pid(frame: HWND, frame_pid: u32) -> Option<u32> {
    let mut found: (u32, u32) = (frame_pid, 0);
    // SAFETY: `find_core` matches WNDENUMPROC and `found` outlives the call.
    let _ = unsafe {
        EnumChildWindows(
            Some(frame),
            Some(find_core),
            LPARAM(std::ptr::from_mut(&mut found) as isize),
        )
    };
    (found.1 != 0).then_some(found.1)
}

unsafe extern "system" fn find_core(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `(u32, u32)` passed by `core_window_pid`.
    let found = unsafe { &mut *(lparam.0 as *mut (u32, u32)) };
    let pid = window_pid(hwnd);
    if pid != found.0 && class_name(hwnd) == "Windows.UI.Core.CoreWindow" {
        found.1 = pid;
        return BOOL::from(false);
    }
    BOOL::from(true)
}

/// The AUMID an app set on this window, if any.
pub fn window_aumid(hwnd: HWND) -> Option<String> {
    // SAFETY: plain call; the store is released when dropped.
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd) }.ok()?;
    property_string(&store, &PKEY_AppUserModel_ID)
}

/// A string property, or `None` if it is empty or not a string.
pub fn property_string(
    store: &IPropertyStore,
    key: &windows::Win32::Foundation::PROPERTYKEY,
) -> Option<String> {
    // SAFETY: `key` is a valid property key.
    let value = unsafe { store.GetValue(key) }.ok()?;
    // SAFETY: `value` is a valid PROPVARIANT owned by us.
    let text = unsafe { PropVariantToStringAlloc(&raw const value) }.ok()?;
    // SAFETY: `text` is a NUL-terminated string from the call above.
    let string = unsafe { text.to_string() }.ok();
    // SAFETY: allocated by PropVariantToStringAlloc, freed once here.
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    string.filter(|value| !value.is_empty())
}

struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// A process's program path and, for a packaged (Store) app, its AUMID.
fn process_identity(pid: u32) -> (Option<PathBuf>, Option<String>) {
    // SAFETY: plain call; the handle is closed by `Process`.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return (None, None);
    };
    let process = Process(handle);
    let mut buffer = vec![0u16; 1024];
    let mut len = u32::try_from(buffer.len()).unwrap_or(0);
    // SAFETY: `buffer` holds `len` characters and outlives the call.
    let exe = unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut len,
        )
    }
    .ok()
    .map(|()| {
        PathBuf::from(String::from_utf16_lossy(
            &buffer[..usize::try_from(len).unwrap_or(0).min(buffer.len())],
        ))
    });
    let mut aumid = vec![0u16; 512];
    let mut aumid_len = u32::try_from(aumid.len()).unwrap_or(0);
    // SAFETY: `aumid` holds `aumid_len` characters and outlives the call.
    let packaged = unsafe {
        GetApplicationUserModelId(
            process.0,
            &raw mut aumid_len,
            Some(PWSTR(aumid.as_mut_ptr())),
        )
    };
    let aumid = (packaged.0 == 0).then(|| {
        let end = usize::try_from(aumid_len)
            .unwrap_or(0)
            .saturating_sub(1)
            .min(aumid.len());
        String::from_utf16_lossy(&aumid[..end])
    });
    (exe, aumid.filter(|id| !id.is_empty()))
}
