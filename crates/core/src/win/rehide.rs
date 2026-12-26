//! Keeps the primary taskbar hidden. Windows shows it again on some events
//! (Start menu, resume, display changes); a WinEvent hook tells us the moment
//! it does, so there is no polling. The hook hears only shows after it is
//! on, so once it is on we look once whether the taskbar is up ([`look`]).
//! If it keeps coming back (another
//! taskbar tool fighting us), it is left visible for 30 s, then hidden
//! again. Where the dock can't show other apps' tray icons (Windows 10),
//! the dock may hold the taskbar up for a moment ([`hold`]).

use std::cell::Cell;
use std::time::Instant;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_SHOW, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, KillTimer,
    OBJID_WINDOW, SW_HIDE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetTimer, SetWindowPos, ShowWindowAsync, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};

use crate::taskbar::{Reshown, ShowRate};

#[derive(Clone, Copy)]
struct Target {
    taskbar: HWND,
    /// The Explorer that owns `taskbar`: the hook hears only it.
    explorer_pid: u32,
    rate: ShowRate,
    /// Paused after a fight: the timer that ends the pause.
    pause: Option<usize>,
    /// Held up by the dock ([`hold`]): its shows are ours, not a fight.
    held: bool,
}

thread_local! {
    // The hook callback has no user-data pointer, so its state lives here.
    // Out-of-context hooks and thread timers call back on the thread that
    // installed them.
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
        end_pause();
        // Installed as the taskbar has just been hidden: Windows may show
        // it a few more times while it lays the screen out.
        let mut rate = ShowRate::new(Instant::now());
        rate.settle(Instant::now());
        TARGET.set(Some(Target {
            taskbar,
            explorer_pid,
            rate,
            pause: None,
            held: false,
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
        // A show between Explorer's hide and this hook was heard by nobody.
        look();
        Some(Self { hook })
    }
}

impl Drop for RehideHook {
    fn drop(&mut self) {
        end_pause();
        TARGET.set(None);
        // SAFETY: `self.hook` came from SetWinEventHook and is removed once.
        let _ = unsafe { UnhookWinEvent(self.hook) };
    }
}

/// The dock is changing the screen's layout itself (edge, size, display
/// scale): Windows shows its taskbar again many times while it catches up,
/// which is no other taskbar tool. Each show is still hidden at once; they
/// count toward a pause only once [`ShowRate::SETTLE`] has passed. A pause
/// that has begun runs on. UI thread only, like the hook.
pub fn settling() {
    if let Some(mut target) = TARGET.get()
        && target.pause.is_none()
    {
        target.rate.settle(Instant::now());
        TARGET.set(Some(target));
    }
}

/// Holds the taskbar up (`shown`) or lets it go: up, Windows' taskbar
/// shows without taking the keyboard and stays; let go, it is hidden
/// again at once. For the dock's tile where other apps' tray icons can't
/// be shown in the dock (Windows 10). A hold is never kept past the dock:
/// every way out gives the taskbar back anyway. UI thread only, like the
/// hook. False when no taskbar is being kept hidden.
pub fn hold(shown: bool) -> bool {
    let Some(mut target) = TARGET.get() else {
        return false;
    };
    if target.held == shown {
        return true;
    }
    target.held = shown;
    if !shown {
        // Explorer may show it again as it settles: that is not a fight.
        target.rate.settle(Instant::now());
    }
    TARGET.set(Some(target));
    if shown {
        // In front of the dock, which sits where it is, without the
        // keyboard. Posted, so a slow Explorer never holds this thread.
        // SAFETY: plain window call on the taskbar's handle; a stale one
        // just fails.
        let _ = unsafe {
            SetWindowPos(
                target.taskbar,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
            )
        };
    } else {
        // SAFETY: posts a hide to the taskbar window; any handle is accepted.
        let _ = unsafe { ShowWindowAsync(target.taskbar, SW_HIDE) };
    }
    true
}

/// The taskbar the hook keeps hidden, while it does.
#[must_use]
pub fn taskbar() -> Option<HWND> {
    TARGET.get().map(|target| target.taskbar)
}

/// Whether the hook already watches `taskbar`, of the same Explorer: then
/// it can stay on rather than be taken off and put on again, with a gap
/// between in which a show goes unheard (KD-399).
#[must_use]
pub fn watches(taskbar: HWND) -> bool {
    let Some(target) = TARGET.get() else {
        return false;
    };
    let mut explorer_pid = 0u32;
    // SAFETY: `explorer_pid` is a valid out-pointer for the call.
    unsafe { GetWindowThreadProcessId(taskbar, Some(&raw mut explorer_pid)) };
    target.taskbar == taskbar && explorer_pid != 0 && target.explorer_pid == explorer_pid
}

/// Looks once whether the taskbar is up, and hides it if so. The hook hears
/// only the shows after it is on: Windows shows its taskbar again as it lays
/// the screen out (KD-389), and one of those between Explorer's hide and the
/// hook would stay up until the next (KD-399). Not while the dock holds it
/// or a fight's pause runs. UI thread only, like the hook. True if it was
/// up and is being hidden.
pub fn look() -> bool {
    let Some(target) = TARGET.get() else {
        return false;
    };
    if target.held || target.pause.is_some() {
        return false;
    }
    // SAFETY: reads a flag of any window handle.
    if !unsafe { IsWindowVisible(target.taskbar) }.as_bool() {
        return false;
    }
    // Up here is either a show nobody heard (KD-399) or the dock's own hide,
    // posted to Explorer and not yet taken: from here the two look the same.
    tracing::info!(
        "taskbar: still up as the watch on it began (a show not heard, or our own hide still on its way); hiding it"
    );
    // SAFETY: posts a hide to the taskbar window; any handle is accepted.
    let _ = unsafe { ShowWindowAsync(target.taskbar, SW_HIDE) };
    true
}

/// Stops a pause's timer, if one runs.
fn end_pause() {
    if let Some(mut target) = TARGET.get()
        && let Some(timer) = target.pause.take()
    {
        // SAFETY: a thread timer we set; killing it twice is harmless.
        let _ = unsafe { KillTimer(None, timer) };
        TARGET.set(Some(target));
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
    if target.taskbar != hwnd || target.pause.is_some() || target.held {
        return;
    }
    if target.rate.shown(Instant::now()) == Reshown::Pause {
        let ms = u32::try_from(ShowRate::PAUSE.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: a thread timer (no window); `resume` matches TIMERPROC
        // and lives for the program.
        let timer = unsafe { SetTimer(None, 0, ms, Some(resume)) };
        tracing::warn!(
            pause_s = ShowRate::PAUSE.as_secs(),
            "the taskbar keeps coming back (another taskbar tool?); leaving it visible for a while"
        );
        // Without a timer the pause would never end: keep hiding instead.
        if timer != 0 {
            target.pause = Some(timer);
            TARGET.set(Some(target));
            return;
        }
    }
    TARGET.set(Some(target));
    // Said, so that what watches the taskbar (a check, or a person reading
    // the log) can tell Windows' own show, answered here, from a taskbar
    // that something of ours holds up.
    tracing::debug!("taskbar: Windows showed it again; hiding it");
    // SAFETY: posts a hide to the taskbar window; any handle is accepted.
    let _ = unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
}

/// The pause is over: hide the taskbar again if it is showing.
unsafe extern "system" fn resume(_hwnd: HWND, _msg: u32, timer: usize, _time: u32) {
    // SAFETY: the thread timer that called us; one-shot.
    let _ = unsafe { KillTimer(None, timer) };
    let Some(mut target) = TARGET.get() else {
        return;
    };
    if target.pause != Some(timer) {
        return;
    }
    target.pause = None;
    target.rate = ShowRate::new(Instant::now());
    TARGET.set(Some(target));
    // SAFETY: reads a flag of any window handle.
    if unsafe { IsWindowVisible(target.taskbar) }.as_bool() {
        tracing::info!("hiding the taskbar again after the pause");
        // SAFETY: posts a hide to the taskbar window; any handle is accepted.
        let _ = unsafe { ShowWindowAsync(target.taskbar, SW_HIDE) };
    }
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "tests")]
mod tests {
    use std::time::Duration;

    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE,
        PeekMessageW, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_POPUP, WS_VISIBLE,
    };
    use windows::core::w;

    use super::*;

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: Windows passes our arguments through unchanged.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// A shown window of this thread, standing in for a taskbar that
    /// Windows showed again before the hook was on. The hook watches its
    /// owner, this process, whose shows it skips: only [`look`] can hide it.
    fn shown() -> HWND {
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("KaleoRehideTest"),
            ..Default::default()
        };
        // SAFETY: a valid class; the second registration just fails.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: plain values; the class is registered.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("KaleoRehideTest"),
                w!(""),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
        }
        .expect("a window");
        assert!(visible(hwnd), "shown to begin with");
        hwnd
    }

    fn visible(hwnd: HWND) -> bool {
        // SAFETY: reads a flag of our own window.
        unsafe { IsWindowVisible(hwnd) }.as_bool()
    }

    /// Runs this thread's messages for up to 2 s, until `hwnd` is hidden.
    fn pump_until_hidden(hwnd: HWND) {
        let started = Instant::now();
        while visible(hwnd) && started.elapsed() < Duration::from_secs(2) {
            let mut msg = MSG::default();
            // SAFETY: a valid out-pointer; this thread's own messages.
            if unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                // SAFETY: a message Windows just gave us.
                unsafe { DispatchMessageW(&raw const msg) };
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn close(hwnd: HWND) {
        // SAFETY: our own window, on its own thread.
        unsafe { DestroyWindow(hwnd) }.expect("closed");
    }

    #[test]
    fn a_taskbar_shown_before_the_hook_is_hidden_when_it_goes_on() {
        let taskbar = shown();
        let hook = RehideHook::install(taskbar).expect("the hook");
        pump_until_hidden(taskbar);
        assert!(
            !visible(taskbar),
            "shown between the hide and the hook, and left up (KD-399)"
        );
        drop(hook);
        close(taskbar);
    }

    #[test]
    fn the_same_taskbar_is_watched_already() {
        let taskbar = shown();
        let other = shown();
        let hook = RehideHook::install(taskbar).expect("the hook");
        assert!(watches(taskbar));
        assert!(!watches(other));
        drop(hook);
        assert!(!watches(taskbar), "nothing is watched once the hook is off");
        close(taskbar);
        close(other);
    }

    #[test]
    fn a_taskbar_the_dock_holds_up_is_left_up() {
        let taskbar = shown();
        let hook = RehideHook::install(taskbar).expect("the hook");
        pump_until_hidden(taskbar);
        assert!(hold(true));
        pump_until_visible(taskbar);
        assert!(visible(taskbar), "held up");
        assert!(!look(), "a held taskbar is not hidden");
        assert!(hold(false));
        pump_until_hidden(taskbar);
        assert!(!visible(taskbar), "let go, it is hidden again");
        drop(hook);
        close(taskbar);
    }

    /// Runs this thread's messages for up to 2 s, until `hwnd` is shown.
    fn pump_until_visible(hwnd: HWND) {
        let started = Instant::now();
        while !visible(hwnd) && started.elapsed() < Duration::from_secs(2) {
            let mut msg = MSG::default();
            // SAFETY: a valid out-pointer; this thread's own messages.
            if unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                // SAFETY: a message Windows just gave us.
                unsafe { DispatchMessageW(&raw const msg) };
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
