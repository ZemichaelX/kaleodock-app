//! Turns the shell messages the dock window receives into [`ShellEvent`]s.
//!
//! The dock window is subclassed: our procedure sees each message, lets the
//! original procedure (Tauri's) run first, then reacts. Work that moves
//! windows is posted back to the queue and handled on its own turn, so the
//! handler never runs re-entrantly inside another window message.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Power::{
    HPOWERNOTIFY, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
    UnregisterPowerSettingNotification,
};
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_ESCAPE,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_WINDOW_HANDLE, GetClassNameW, PBT_APMRESUMEAUTOMATIC, PBT_POWERSETTINGCHANGE,
    PostMessageW, RegisterWindowMessageW, SET_WINDOW_POS_FLAGS, SM_CXDRAG, SM_CYDRAG,
    SWP_HIDEWINDOW, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, WINDOWPOS, WM_ACTIVATE,
    WM_APP, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_HOTKEY, WM_NCDESTROY,
    WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WM_TIMECHANGE, WM_WINDOWPOSCHANGED,
    WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};
use windows::core::w;

use super::appbar::{Notify, notify};
use super::cover;

/// Message the shell sends AppBar notifications with.
pub const APPBAR_CALLBACK: u32 = WM_APP + 0x4B;
/// Message we post to ourselves to handle an event on its own turn.
const DEFERRED: u32 = WM_APP + 0x4C;
const SUBCLASS_ID: usize = 0x4B44; // "KD"
/// The hotkey id that holds Esc while an app is being dragged.
const DRAG_ESCAPE_HOTKEY: usize = 0x4B45;

/// AppBar notification codes (`ABN_*`), from `shellapi.h`.
const ABN_POSCHANGED: usize = 1;
const ABN_FULLSCREENAPP: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellEvent {
    /// Another AppBar or the taskbar changed: re-claim our band.
    AppBarPositionChanged,
    /// A full-screen app opened (true) or closed (false) on our monitor.
    FullscreenApp(bool),
    /// Explorer started or restarted: register again, hide the taskbar again.
    TaskbarCreated,
    /// Monitors, resolution or scaling changed.
    DisplayChanged,
    /// The PC woke from sleep.
    Resumed,
    /// Windows is signing out or shutting down. Handled synchronously: the
    /// process may end as soon as the message returns.
    SessionEnding,
    /// A system setting changed (light or dark apps, high contrast, ...).
    /// The handler re-reads what it needs; most of these change nothing.
    SettingsChanged,
    /// Posted by the app after it showed the dock: work that can wait one
    /// turn of the message loop (drawing the shadow) runs on it.
    Shown,
    /// Esc was pressed while an app was being dragged (see
    /// [`catch_escape`]).
    DragEscape,
    /// A taskbar change sent to Explorer (the UI never waits for one) has
    /// finished: watch the taskbar and place the dock again.
    TaskbarSettled,
    /// The session was locked (`true`) or unlocked (see [`watch_screen`]).
    Locked(bool),
    /// The display went on (`true`, dimmed included) or off (see
    /// [`watch_screen`]).
    Display(bool),
    /// Posted by the app's quit when the event loop hasn't ended: the exit
    /// runs here instead. The window's messages still come while the loop
    /// is held in a wait (a web view being made pumps them), and this hook
    /// runs before the window library's own handler. Handled synchronously,
    /// as [`Self::SessionEnding`]: the process ends once it returns.
    QuitNow,
    /// Windows brought its own taskbar to the front (its Win+T or Win+B,
    /// with the taskbar hidden), told by the window tracker ([`tell`]).
    TaskbarInFront,
    /// Explorer answered a band request with a band other than the one the
    /// dock was placed by (`appbar::AppBar::reserve`): place it again.
    BandAnswered,
    /// The PC's clock or its time zone was set, by the user or by Windows.
    TimeSet,
    /// Posted by the dock to itself: look again whether an app has the
    /// whole screen (KD-211: Windows' notice alone isn't enough).
    FullscreenLook,
    /// Told by the window tracker while the dock has stepped back for a
    /// full-screen app: a window went, hid or gave up the front, so the
    /// dock looks now whether the app still has the screen.
    FullscreenStirred,
    /// Told by the window tracker when a clear, click-through window came
    /// over the whole of a screen (an overlay started after the dock): the
    /// dock asks again whether an app has the screen, and guards for one
    /// that starts under it (KD-346). The dock tells it itself too, when
    /// an ask's answer came back while it was busy.
    FullscreenAsk,
    /// A look for a full-screen app came back while the dock was busy, so
    /// its answer was lost: the dock looks once more (KD-353). As every
    /// event here it is tried again each turn until the dock is free.
    FullscreenLookAgain,
    /// The dock isn't on top of the plain windows any more, and it didn't
    /// step back for a full-screen app: it takes its place again (KD-405).
    /// Told as Windows moves the dock in its order, and at a change of the
    /// window in front ([`look_on_top`]).
    PlaceLost,
}

impl ShellEvent {
    fn code(self) -> usize {
        match self {
            Self::AppBarPositionChanged => 1,
            Self::FullscreenApp(false) => 2,
            Self::FullscreenApp(true) => 3,
            Self::TaskbarCreated => 4,
            Self::DisplayChanged => 5,
            Self::Resumed => 6,
            Self::SessionEnding => 7,
            Self::SettingsChanged => 8,
            Self::Shown => 9,
            Self::DragEscape => 10,
            Self::TaskbarSettled => 11,
            Self::Locked(false) => 12,
            Self::Locked(true) => 13,
            Self::Display(false) => 14,
            Self::Display(true) => 15,
            Self::QuitNow => 16,
            Self::TaskbarInFront => 17,
            Self::BandAnswered => 18,
            Self::TimeSet => 19,
            Self::FullscreenLook => 20,
            Self::FullscreenStirred => 21,
            Self::FullscreenAsk => 22,
            Self::FullscreenLookAgain => 23,
            Self::PlaceLost => 24,
        }
    }

    fn from_code(code: usize) -> Option<Self> {
        Some(match code {
            1 => Self::AppBarPositionChanged,
            2 => Self::FullscreenApp(false),
            3 => Self::FullscreenApp(true),
            4 => Self::TaskbarCreated,
            5 => Self::DisplayChanged,
            6 => Self::Resumed,
            7 => Self::SessionEnding,
            8 => Self::SettingsChanged,
            9 => Self::Shown,
            10 => Self::DragEscape,
            11 => Self::TaskbarSettled,
            12 => Self::Locked(false),
            13 => Self::Locked(true),
            14 => Self::Display(false),
            15 => Self::Display(true),
            16 => Self::QuitNow,
            17 => Self::TaskbarInFront,
            18 => Self::BandAnswered,
            19 => Self::TimeSet,
            20 => Self::FullscreenLook,
            21 => Self::FullscreenStirred,
            22 => Self::FullscreenAsk,
            23 => Self::FullscreenLookAgain,
            24 => Self::PlaceLost,
            _ => return None,
        })
    }
}

type Handler = RefCell<Box<dyn FnMut(ShellEvent)>>;

fn taskbar_created_message() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    // SAFETY: the name is a static wide literal.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Hooks `hwnd`'s messages and calls `handler` with shell events on the
/// window's thread. The window is already frameless (`frameless::adopt`):
/// a tool window, so the dock never shows in Alt+Tab or Task View, that a
/// click never activates, like the taskbar: a click leaves the keyboard
/// with the app in front, and when an app is minimised Windows hands the
/// front to the next app, never to the dock. The dock still takes the
/// keyboard when it asks for it (its shortcut).
pub fn attach(hwnd: HWND, handler: Box<dyn FnMut(ShellEvent)>) -> windows::core::Result<()> {
    let _ = taskbar_created_message();
    let data = Box::into_raw(Box::new(RefCell::new(handler)));
    // SAFETY: `data` is a valid heap pointer we own; it is handed to the
    // subclass and freed exactly once, in WM_NCDESTROY.
    let attached =
        unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, data as usize) };
    if attached.as_bool() {
        ATTACHED.store(hwnd.0 as isize, Ordering::SeqCst);
        // Lock and unlock news for this session (WM_WTSSESSION_CHANGE).
        // Without it Keep awake's "Stop when I lock the PC" and the memory
        // recycle on the lock screen are lost. One registration serves both.
        // SAFETY: `hwnd` is our live window; the registration ends in
        // WM_NCDESTROY.
        let session = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) };
        if let Err(err) = &session {
            tracing::warn!(%err, "shell window: no lock news");
        }
        SESSION_WATCH.store(session.is_ok(), Ordering::SeqCst);
        Ok(())
    } else {
        // SAFETY: the subclass was not installed, so we still own `data`.
        drop(unsafe { Box::from_raw(data) });
        Err(windows::core::Error::from_thread())
    }
}

/// The window [`attach`] hooked, for [`tell`]. 0: none.
static ATTACHED: AtomicIsize = AtomicIsize::new(0);

/// Queues `event` for the attached window's handler, from any thread.
pub fn tell(event: ShellEvent) {
    let hwnd = ATTACHED.load(Ordering::SeqCst);
    if hwnd != 0 {
        post(HWND(hwnd as *mut _), event);
    }
}

/// Tells the dock if it lost its place on top ([`ShellEvent::PlaceLost`]).
/// For the window tracker, at a change of the window in front: that is
/// when a plain window comes over a dock that isn't topmost. A hidden dock
/// is asked about too: its reveal must not come in under a window.
pub fn look_on_top() {
    let hwnd = ATTACHED.load(Ordering::SeqCst);
    if hwnd == 0 || cover::dock_is_back() {
        return;
    }
    let dock = HWND(hwnd as *mut _);
    if !super::on_top::standing(dock).holds() {
        post(dock, ShellEvent::PlaceLost);
    }
}

/// Whether a window change took the dock out of the topmost windows while
/// it isn't back for a full-screen app.
fn place_lost(hwnd: HWND, pos: Option<&WINDOWPOS>) -> bool {
    pos.is_some_and(|pos| pos.flags & SWP_NOZORDER == SET_WINDOW_POS_FLAGS(0))
        && !cover::dock_is_back()
        && !cover::is_topmost(hwnd)
}

/// Whether `hwnd` is one of Windows' own taskbars (the main one or another
/// screen's).
#[must_use]
pub fn is_taskbar(hwnd: HWND) -> bool {
    let mut class = [0u16; 32];
    // SAFETY: `class` is a valid buffer of its stated length; a stale
    // handle reads nothing.
    let len = unsafe { GetClassNameW(hwnd, &mut class) };
    let name = String::from_utf16_lossy(&class[..usize::try_from(len).unwrap_or(0)]);
    name == "Shell_TrayWnd" || name == "Shell_SecondaryTrayWnd"
}

/// Whether [`attach`]'s lock and unlock registration took.
static SESSION_WATCH: AtomicBool = AtomicBool::new(false);

/// The display-state registration [`watch_screen`] made, to undo when the
/// window goes. 0: none.
static DISPLAY_WATCH: AtomicIsize = AtomicIsize::new(0);

/// Asks Windows to tell `hwnd` when the display goes off or on
/// ([`ShellEvent::Display`]; Windows sends the current state straight
/// away). Lock and unlock ([`ShellEvent::Locked`]) already come from
/// [`attach`]'s registration. Both are messages to the window: no polling.
/// Undone when the window is destroyed. Returns whether both lock and
/// display news will come.
pub fn watch_screen(hwnd: HWND) -> bool {
    // SAFETY: the GUID is a static; the handle is our own window, as the
    // window-handle flag says.
    let display = unsafe {
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            std::ptr::from_ref(&GUID_CONSOLE_DISPLAY_STATE),
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
    };
    match display {
        Ok(handle) => {
            DISPLAY_WATCH.store(handle.0, Ordering::SeqCst);
            SESSION_WATCH.load(Ordering::SeqCst)
        }
        Err(err) => {
            tracing::warn!(%err, "shell: no display notifications");
            false
        }
    }
}

/// Undoes [`watch_screen`]. Harmless if it never ran.
fn unwatch_screen() {
    let handle = DISPLAY_WATCH.swap(0, Ordering::SeqCst);
    if handle != 0 {
        // SAFETY: the handle came from RegisterPowerSettingNotification and
        // the swap above hands it out once.
        let _ = unsafe { UnregisterPowerSettingNotification(HPOWERNOTIFY(handle)) };
    }
}

/// The display's new state from a `PBT_POWERSETTINGCHANGE` broadcast, if
/// that is what it carries: on (`true`, dimmed included) or off.
///
/// # Safety
/// `lparam` must be the broadcast's: null or a valid
/// `POWERBROADCAST_SETTING` with `DataLength` bytes of data.
unsafe fn display_on(lparam: LPARAM) -> Option<bool> {
    let raw = lparam.0 as *const POWERBROADCAST_SETTING;
    // SAFETY: the caller's contract.
    let setting = unsafe { raw.as_ref() }?;
    if setting.PowerSetting != GUID_CONSOLE_DISPLAY_STATE
        || usize::try_from(setting.DataLength).ok()? < size_of::<u32>()
    {
        return None;
    }
    let data = raw
        .cast::<u8>()
        .wrapping_add(std::mem::offset_of!(POWERBROADCAST_SETTING, Data))
        .cast::<[u8; 4]>();
    // SAFETY: the broadcast's data holds at least a DWORD there (checked
    // above), read through the broadcast's own pointer as bytes.
    let state = u32::from_ne_bytes(unsafe { data.read() });
    Some(!crate::recycle::display_off(state))
}

/// While an app is dragged, Esc cancels the drag. The dock never has the
/// keyboard from a click (it never activates), so Esc is held as a hotkey
/// of the dock window for the drag only: `on` takes it, `false` gives it
/// back. Returns whether Windows let us take it.
pub fn catch_escape(hwnd: HWND, on: bool) -> bool {
    let id = i32::try_from(DRAG_ESCAPE_HOTKEY).unwrap_or_default();
    if on {
        // SAFETY: registers a hotkey for our own window; values only.
        unsafe { RegisterHotKey(Some(hwnd), id, MOD_NOREPEAT, u32::from(VK_ESCAPE.0)) }.is_ok()
    } else {
        // SAFETY: unregisters our own hotkey; harmless if it isn't there.
        unsafe { UnregisterHotKey(Some(hwnd), id) }.is_ok()
    }
}

/// How far, in physical pixels, a press may move (each way) and still be a
/// click: Windows' drag threshold, as the taskbar uses it, at the scale of
/// the primary monitor (the dock's) now. Plain `GetSystemMetrics` answers
/// at the scale Windows had when the user signed in, which is wrong once
/// the scale changes without signing out.
#[must_use]
pub fn drag_threshold() -> u32 {
    let dpi = super::monitor::primary_dpi();
    // SAFETY: GetSystemMetricsForDpi takes values only.
    let x = unsafe { GetSystemMetricsForDpi(SM_CXDRAG, dpi) };
    // SAFETY: as above.
    let y = unsafe { GetSystemMetricsForDpi(SM_CYDRAG, dpi) };
    u32::try_from(x.max(y)).unwrap_or(4).max(1)
}

/// Queues `event` for `hwnd`'s handler, to run on a later turn of the
/// window's message loop.
pub fn post(hwnd: HWND, event: ShellEvent) {
    // SAFETY: posting to our own window; no pointers are passed.
    let _ = unsafe { PostMessageW(Some(hwnd), DEFERRED, WPARAM(event.code()), LPARAM(0)) };
}

fn dispatch(hwnd: HWND, handler: &Handler, event: ShellEvent) {
    if let Ok(mut handler) = handler.try_borrow_mut() {
        handler(event);
    } else if event != ShellEvent::SessionEnding {
        // Busy (a nested message): try again on the next turn.
        post(hwnd, event);
    }
}

/// Whether a window change is one Explorer needs to hear about: a move, a
/// resize, a z-order change, a show or a hide. A new clip (the dock's shape
/// follows the pointer over its icons) or a redraw alone isn't.
fn moved(pos: Option<&WINDOWPOS>) -> bool {
    pos.is_none_or(|pos| {
        let unchanged = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
        pos.flags & unchanged != unchanged
            || pos.flags & (SWP_SHOWWINDOW | SWP_HIDEWINDOW) != SET_WINDOW_POS_FLAGS(0)
    })
}

/// Maps a raw window message to the event it means for the dock, if any.
fn classify(msg: u32, wparam: usize, lparam: isize) -> Option<ShellEvent> {
    match msg {
        APPBAR_CALLBACK => match wparam {
            ABN_POSCHANGED => Some(ShellEvent::AppBarPositionChanged),
            ABN_FULLSCREENAPP => Some(ShellEvent::FullscreenApp(lparam != 0)),
            _ => None,
        },
        WM_DISPLAYCHANGE | WM_DPICHANGED => Some(ShellEvent::DisplayChanged),
        WM_POWERBROADCAST if wparam == PBT_APMRESUMEAUTOMATIC as usize => Some(ShellEvent::Resumed),
        WM_TIMECHANGE => Some(ShellEvent::TimeSet),
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => Some(ShellEvent::SettingsChanged),
        WM_HOTKEY if wparam == DRAG_ESCAPE_HOTKEY => Some(ShellEvent::DragEscape),
        WM_WTSSESSION_CHANGE if wparam == WTS_SESSION_LOCK as usize => {
            Some(ShellEvent::Locked(true))
        }
        WM_WTSSESSION_CHANGE if wparam == WTS_SESSION_UNLOCK as usize => {
            Some(ShellEvent::Locked(false))
        }
        _ if msg == taskbar_created_message() && msg != 0 => Some(ShellEvent::TaskbarCreated),
        _ => None,
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: Windows passes our arguments through unchanged; the original
    // procedure must see every message first.
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    let handler = data as *const Handler;

    match msg {
        WM_NCDESTROY => {
            unwatch_screen();
            // SAFETY: last message the window gets: unhook, then free the
            // handler box created in `attach`.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
            }
            // SAFETY: registered in `attach` for this window.
            let _ = unsafe { WTSUnRegisterSessionNotification(hwnd) };
            // SAFETY: `handler` came from Box::into_raw in `attach` and the
            // subclass is gone, so nothing can reach it again.
            drop(unsafe { Box::from_raw(handler.cast_mut()) });
        }
        WM_ACTIVATE => notify(hwnd, Notify::Activated),
        WM_WINDOWPOSCHANGED => {
            // SAFETY: for this message, `lparam` points to the WINDOWPOS.
            let pos = unsafe { (lparam.0 as *const WINDOWPOS).as_ref() };
            if moved(pos) {
                notify(hwnd, Notify::WindowPosChanged);
            }
            if place_lost(hwnd, pos) {
                post(hwnd, ShellEvent::PlaceLost);
            }
        }
        WM_ENDSESSION if wparam.0 != 0 => {
            // SAFETY: `handler` lives until WM_NCDESTROY, which comes later.
            dispatch(hwnd, unsafe { &*handler }, ShellEvent::SessionEnding);
        }
        WM_POWERBROADCAST if wparam.0 == PBT_POWERSETTINGCHANGE as usize => {
            // SAFETY: for this broadcast, `lparam` is a POWERBROADCAST_SETTING.
            if let Some(on) = unsafe { display_on(lparam) } {
                post(hwnd, ShellEvent::Display(on));
            }
        }
        DEFERRED => {
            if let Some(event) = ShellEvent::from_code(wparam.0) {
                // SAFETY: as above.
                dispatch(hwnd, unsafe { &*handler }, event);
            }
        }
        _ => {
            if let Some(event) = classify(msg, wparam.0, lparam.0) {
                post(hwnd, event);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_codes_round_trip() {
        for event in [
            ShellEvent::AppBarPositionChanged,
            ShellEvent::FullscreenApp(false),
            ShellEvent::FullscreenApp(true),
            ShellEvent::TaskbarCreated,
            ShellEvent::DisplayChanged,
            ShellEvent::Resumed,
            ShellEvent::SessionEnding,
            ShellEvent::SettingsChanged,
            ShellEvent::Shown,
            ShellEvent::DragEscape,
            ShellEvent::TaskbarSettled,
            ShellEvent::Locked(false),
            ShellEvent::Locked(true),
            ShellEvent::Display(false),
            ShellEvent::Display(true),
            ShellEvent::QuitNow,
            ShellEvent::TaskbarInFront,
            ShellEvent::BandAnswered,
            ShellEvent::TimeSet,
            ShellEvent::FullscreenLook,
            ShellEvent::FullscreenStirred,
            ShellEvent::FullscreenAsk,
            ShellEvent::FullscreenLookAgain,
            ShellEvent::PlaceLost,
        ] {
            assert_eq!(ShellEvent::from_code(event.code()), Some(event));
        }
        assert_eq!(ShellEvent::from_code(0), None);
    }

    #[test]
    fn classifies_appbar_notifications() {
        assert_eq!(
            classify(APPBAR_CALLBACK, ABN_FULLSCREENAPP, 1),
            Some(ShellEvent::FullscreenApp(true))
        );
        assert_eq!(
            classify(APPBAR_CALLBACK, ABN_POSCHANGED, 0),
            Some(ShellEvent::AppBarPositionChanged)
        );
        assert_eq!(classify(APPBAR_CALLBACK, 0, 0), None);
        assert_eq!(classify(WM_TIMECHANGE, 0, 0), Some(ShellEvent::TimeSet));
        assert_eq!(
            classify(WM_DPICHANGED, 0, 0),
            Some(ShellEvent::DisplayChanged)
        );
        assert_eq!(
            classify(WM_HOTKEY, DRAG_ESCAPE_HOTKEY, 0),
            Some(ShellEvent::DragEscape)
        );
        assert_eq!(classify(WM_HOTKEY, 1, 0), None);
        assert_eq!(
            classify(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK as usize, 0),
            Some(ShellEvent::Locked(true))
        );
        assert_eq!(
            classify(WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK as usize, 0),
            Some(ShellEvent::Locked(false))
        );
        // Remote connects and the like: not the lock screen.
        assert_eq!(classify(WM_WTSSESSION_CHANGE, 1, 0), None);
    }
}
