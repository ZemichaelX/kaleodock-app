//! Keeps the primary taskbar hidden. Windows shows it again on some events
//! (Start menu, resume, display changes); a WinEvent hook tells us the moment
//! it does, so there is no polling.

use std::cell::Cell;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_SHOW, GetWindowThreadProcessId, OBJID_WINDOW, SW_HIDE, ShowWindowAsync,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

/// If Windows shows the taskbar more often than this, something is fighting
/// us (another taskbar tool, a shell bug). We stop instead of spinning.
const MAX_REHIDES_PER_WINDOW: u32 = 10;
const RATE_WINDOW: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
struct Target {
    taskbar: HWND,
    window_start: Instant,
    count: u32,
}

thread_local! {
    // The hook callback has no user-data pointer, so its state lives here.
    // Out-of-context hooks call back on the thread that installed them.
    static TARGET: Cell<Option<Target>> = const { Cell::new(None) };
}

/// The installed hook. Dropping it removes the hook.
#[derive(Debug)]
pub struct RehideHook {
    hook: HWINEVENTHOOK,
}

impl RehideHook {
    /// Watches `taskbar` and hides it whenever it is shown. Must be called on
    /// a thread with a message loop (the UI thread).
    pub fn install(taskbar: HWND) -> Option<Self> {
        let mut explorer_pid = 0u32;
        // SAFETY: `explorer_pid` is a valid out-pointer for the call.
        unsafe { GetWindowThreadProcessId(taskbar, Some(&raw mut explorer_pid)) };
        if explorer_pid == 0 {
            return None;
        }
        TARGET.set(Some(Target {
            taskbar,
            window_start: Instant::now(),
            count: 0,
        }));
        // SAFETY: `on_show` matches WINEVENTPROC and lives for the program;
        // out-of-context hooks need no DLL.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_SHOW,
                None,
                Some(on_show),
                explorer_pid,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            TARGET.set(None);
            return None;
        }
        Some(Self { hook })
    }
}

impl Drop for RehideHook {
    fn drop(&mut self) {
        TARGET.set(None);
        // SAFETY: `self.hook` came from SetWinEventHook and is removed once.
        let _ = unsafe { UnhookWinEvent(self.hook) };
    }
}

unsafe extern "system" fn on_show(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != OBJID_WINDOW.0 {
        return;
    }
    let Some(mut target) = TARGET.get() else {
        return;
    };
    if target.taskbar != hwnd {
        return;
    }
    if target.window_start.elapsed() > RATE_WINDOW {
        target.window_start = Instant::now();
        target.count = 0;
    }
    target.count += 1;
    if target.count > MAX_REHIDES_PER_WINDOW {
        tracing::warn!("the taskbar keeps coming back; leaving it visible");
        TARGET.set(None);
        return;
    }
    TARGET.set(Some(target));
    // SAFETY: posts a hide to the taskbar window; any handle is accepted.
    let _ = unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
}
