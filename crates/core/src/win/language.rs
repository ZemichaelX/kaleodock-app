//! The keyboard layouts installed for the signed-in user, the one the app
//! in front types in, switching it, and a watch that says when either
//! changes (`crate::language`).
//!
//! Kaleo installs, removes and reorders nothing. Switching asks the
//! window in front to change its own input language, which is what the
//! language bar and Win + Space do. The watch is Windows' shell
//! notification (a window comes to the front, the input language
//! changes): nothing is polled.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LCIDToLocaleName};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetMessageW, GetWindowThreadProcessId, HSHELL_WINDOWACTIVATED, IsWindow, MSG, PostMessageW,
    PostThreadMessageW, RegisterClassW, RegisterShellHookWindow, RegisterWindowMessageW,
    WM_INPUTLANGCHANGEREQUEST, WM_QUIT, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::language::{Layout, View, badge, keyboard, region, short, subject};

/// `HSHELL_RUDEAPPACTIVATED`: a window came to the front (the shell's
/// other word for it).
const HSHELL_RUDEAPPACTIVATED: u32 = 0x8004;
/// `HSHELL_LANGUAGE`: the input language changed.
const HSHELL_LANGUAGE: u32 = 8;
/// `LOCALE_SLOCALIZEDDISPLAYNAME`: "English (United States)".
const DISPLAY_NAME: u32 = 0x0000_0002;
/// `LOCALE_SISO639LANGNAME`: "en".
const TWO_LETTERS: u32 = 0x0000_0059;
/// `LOCALE_SISO3166CTRYNAME`: "US".
const REGION: u32 = 0x0000_005A;
/// `LOCALE_SISO639LANGNAME2`: "eng".
const THREE_LETTERS: u32 = 0x0000_0067;

/// A layout's handle as a number: its low 32 bits are all of it (Windows
/// sign-extends them on 64-bit).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn id_of(layout: HKL) -> u32 {
    layout.0 as usize as u32
}

/// The handle for a layout's number, sign-extended as Windows has it.
#[allow(clippy::cast_possible_wrap)]
fn layout_of(id: u32) -> HKL {
    HKL(id as i32 as isize as _)
}

fn text(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// One piece of what Windows knows of a locale ("en-US").
fn locale_info(locale: &HSTRING, what: u32) -> String {
    let mut buffer = [0u16; 128];
    // SAFETY: `locale` and `buffer` outlive the call; the buffer's length
    // is passed with it.
    let written = unsafe { GetLocaleInfoEx(locale, what, Some(&mut buffer)) };
    if written > 0 {
        text(&buffer)
    } else {
        String::new()
    }
}

/// The key Windows keeps a layout's own name under: for a plain layout
/// its high word, for a named variant the entry with its layout id, for
/// an input method the whole handle.
fn layout_key(id: u32) -> Option<String> {
    let device = id >> 16;
    if device & 0xF000 == 0xE000 {
        return Some(format!("{id:08X}"));
    }
    if device & 0xF000 != 0xF000 {
        return Some(format!("{device:08X}"));
    }
    // A variant ("United States-International"): the layouts' list is
    // searched for its layout id.
    let wanted = format!("{:04X}", device & 0x0FFF);
    let all = super::privacy::Key::open(HKEY_LOCAL_MACHINE, LAYOUTS, false)?.children();
    all.into_iter().find(|name| {
        registry_text(&format!("{LAYOUTS}\\{name}"), w!("Layout Id"))
            .is_some_and(|found| found.eq_ignore_ascii_case(&wanted))
    })
}

/// Where Windows lists every keyboard layout it has.
const LAYOUTS: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";

/// A text value under the machine's hive.
fn registry_text(path: &str, name: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 260];
    let mut size = u32::try_from(size_of_val(&buffer)).ok()?;
    // SAFETY: `buffer` and `size` outlive the call and `size` is the
    // buffer's size in bytes; only text is accepted.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(path),
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    read.is_ok().then(|| text(&buffer))
}

/// The layout's own name: Windows' name for it in the user's language,
/// else its plain name.
fn layout_name(id: u32) -> String {
    let Some(key) = layout_key(id) else {
        return String::new();
    };
    let path = format!("{LAYOUTS}\\{key}");
    if let Some(indirect) = registry_text(&path, w!("Layout Display Name")) {
        let mut buffer = [0u16; 260];
        // SAFETY: the source string and `buffer` outlive the call.
        let loaded = unsafe { SHLoadIndirectString(&HSTRING::from(indirect), &mut buffer, None) };
        if loaded.is_ok() {
            let name = text(&buffer);
            if !name.is_empty() {
                return name;
            }
        }
    }
    registry_text(&path, w!("Layout Text")).unwrap_or_default()
}

/// What the tile and the list show of one layout.
fn describe(layout: HKL) -> Layout {
    let id = id_of(layout);
    let language = id & 0xFFFF;
    let mut name = [0u16; 85];
    // SAFETY: `name` outlives the call and its length is passed with it.
    let written = unsafe { LCIDToLocaleName(language, Some(&mut name), 0) };
    let locale = HSTRING::from(if written > 0 {
        text(&name)
    } else {
        String::new()
    });
    Layout {
        id,
        short: short(&locale_info(&locale, THREE_LETTERS)),
        region: region(&locale_info(&locale, REGION)),
        badge: badge(&locale_info(&locale, TWO_LETTERS)),
        name: locale_info(&locale, DISPLAY_NAME),
        keyboard: keyboard(&layout_name(id)),
    }
}

/// A window as a number, and the thread that owns it.
type Window = (isize, u32);

/// The window in front, and whether it is one of Kaleo's own.
fn front() -> Option<(Window, bool)> {
    // SAFETY: no arguments; gives a handle or none.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    let mut process = 0u32;
    // SAFETY: a window handle Windows just gave; `process` outlives the call.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    (thread != 0).then_some(((window.0 as isize, thread), process == std::process::id()))
}

/// Reads the layouts, remembering what each one is called: a window
/// coming to the front asks again, and the names do not change.
#[derive(Default)]
pub struct Reader {
    known: std::collections::HashMap<u32, Layout>,
    /// The last window in front that was not Kaleo's own.
    last: Option<Window>,
}

impl Reader {
    /// The installed layouts and the one the app in front types in.
    pub fn read(&mut self) -> View {
        // SAFETY: with no buffer, the call gives how many there are.
        let count = unsafe { GetKeyboardLayoutList(None) };
        let mut handles = vec![HKL::default(); usize::try_from(count).unwrap_or(0)];
        // SAFETY: `handles` holds `count` handles.
        let filled = unsafe { GetKeyboardLayoutList(Some(&mut handles)) };
        handles.truncate(usize::try_from(filled).unwrap_or(0));
        let active = self.subject().map(|(_, thread)| {
            // SAFETY: a thread id Windows gave; reads its layout.
            id_of(unsafe { GetKeyboardLayout(thread) })
        });
        let layouts = handles
            .into_iter()
            .map(|handle| {
                self.known
                    .entry(id_of(handle))
                    .or_insert_with(|| describe(handle))
                    .clone()
            })
            .collect();
        View { layouts, active }
    }

    /// The window the tile speaks of (`crate::language::subject`): the
    /// one in front, or while Kaleo's own is in front, the last other
    /// app's if it is still there.
    fn subject(&mut self) -> Option<Window> {
        let last = self.last.filter(|(window, _)| {
            // SAFETY: asks only whether the handle still names a window.
            unsafe { IsWindow(Some(HWND(*window as _))) }.as_bool()
        });
        self.last = subject(front(), last);
        self.last
    }

    /// Asks that app to type in layout `id`, as the language bar does.
    /// Nothing happens with no such window.
    pub fn switch(&mut self, id: u32) {
        let Some((window, _)) = self.subject() else {
            return;
        };
        // SAFETY: a posted message with a layout handle Windows listed;
        // the window decides what to do with it.
        let posted = unsafe {
            PostMessageW(
                Some(HWND(window as _)),
                WM_INPUTLANGCHANGEREQUEST,
                WPARAM(0),
                LPARAM(layout_of(id).0 as isize),
            )
        };
        if let Err(err) = posted {
            tracing::debug!(%err, "language: the window took no request");
        }
    }
}

/// What the watch calls when a window came to the front or the input
/// language changed. On the watch's own thread.
pub type Changed = Box<dyn Fn() + Send>;

thread_local! {
    /// The shell's message number and what to call, for this thread's
    /// hidden window.
    static HEARD: std::cell::RefCell<Option<(u32, Changed)>> =
        const { std::cell::RefCell::new(None) };
}

/// A running watch. Dropping it ends its thread.
pub struct Watch {
    thread_id: u32,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watch {
    /// Starts watching. `None` when there is no thread for it.
    #[must_use]
    pub fn start(changed: Changed) -> Option<Self> {
        let (ready, started) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("language-watch".into())
            .spawn(move || watch(changed, &ready))
            .ok()?;
        let thread_id = started.recv().ok().flatten()?;
        Some(Self {
            thread_id,
            thread: Some(thread),
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: posts a quit to the watch's own thread, by its id.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The watch's thread: a hidden window that hears the shell, and a
/// message loop. It wakes only for a message.
fn watch(changed: Changed, ready: &std::sync::mpsc::Sender<Option<u32>>) {
    let Some(window) = hidden_window() else {
        tracing::warn!("language: no window to hear the shell; the tile does not follow changes");
        let _ = ready.send(None);
        return;
    };
    // SAFETY: registers our hidden window for shell notifications.
    let hooked = unsafe { RegisterShellHookWindow(window) }.as_bool();
    if !hooked {
        tracing::warn!(
            "language: the shell tells this window nothing; the tile does not follow changes"
        );
    }
    // SAFETY: a static string; gives the shell's message number.
    let shell = unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) };
    HEARD.set(Some((shell, changed)));
    // SAFETY: no arguments; this thread's own id.
    let _ = ready.send(Some(unsafe {
        windows::Win32::System::Threading::GetCurrentThreadId()
    }));
    let mut message = MSG::default();
    // SAFETY: a standard message loop on this thread.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.as_bool() {
        // SAFETY: `message` came from GetMessageW.
        unsafe { DispatchMessageW(&raw const message) };
    }
    HEARD.set(None);
    // SAFETY: the window this thread made, destroyed once.
    let _ = unsafe { DestroyWindow(window) };
}

fn hidden_window() -> Option<HWND> {
    // SAFETY: the module handle of this program.
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance.into(),
        lpszClassName: w!("KaleoDockLanguage"),
        ..Default::default()
    };
    // SAFETY: `class` is valid; registering twice just fails.
    unsafe { RegisterClassW(&raw const class) };
    // SAFETY: a hidden popup of our class, never shown. It must be
    // top-level (not message-only) to receive shell hook messages.
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("KaleoDockLanguage"),
            w!("Kaleo Dock language"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
    .ok()?;
    // Never shown, but frameless like every window of ours.
    super::frameless::adopt(window).ok()?;
    Some(window)
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    HEARD.with(|heard| {
        if let Ok(heard) = heard.try_borrow()
            && let Some((shell, changed)) = heard.as_ref()
            && message == *shell
        {
            let what = u32::try_from(wparam.0).unwrap_or(0);
            if matches!(
                what,
                HSHELL_LANGUAGE | HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED
            ) {
                changed();
            }
        }
    });
    // SAFETY: the default handling for a message of our own window.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
