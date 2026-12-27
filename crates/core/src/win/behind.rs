//! Tells when what is behind a place on the screen may have changed: the
//! Island sits over other programs' windows and takes its tone from them.
//!
//! One thread, only while someone watches, asleep until Windows says
//! something changed: another window in front, one minimised or restored,
//! a virtual desktop switched (cloaked), the desktop lifted over all windows
//! or put back (Win+D), or one of two windows moved, sized, hidden or
//! closed: the topmost app window over the place, and the one in front,
//! which can be snapped or dragged there. So the busy "a window moved" event
//! is only heard from two programs at most. Nothing polls: a
//! change is told at once, and once more when the windows have settled.
//! What a window draws inside itself (a page scrolled from dark to light)
//! raises no event and is not heard.

use std::cell::RefCell;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tracing::{debug, warn};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER, EVENT_OBJECT_UNCLOAKED,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GUI_INMOVESIZE,
    GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetMessageW, GetWindowRect,
    GetWindowThreadProcessId, IsWindowVisible, KillTimer, MSG, OBJID_WINDOW, PM_NOREMOVE,
    PeekMessageW, PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
    WM_APP, WM_QUIT, WM_TIMER,
};

use super::apps;
use super::desktop_layer::windows_over_desktop;
use super::monitor::from_win;
use super::peek_scene::frame_bounds;
use super::shell_order::{ShellOrder, is_new_order};
use crate::appbar::Rect;

/// Windows' own maximise and restore animations end within this.
const SETTLE_MS: u32 = 500;
/// Posted to the thread when the place moved: which window is under it is
/// looked up again.
const LOOK: u32 = WM_APP + 0x44;

/// Hears that what is behind the place may have changed, on the watch's
/// own thread.
pub type Changed = Box<dyn Fn() + Send>;

struct State {
    place: Arc<Mutex<Rect>>,
    changed: Changed,
    /// The windows whose moves are heard, the one under the place and the
    /// one in front, and the hooks on their threads.
    followed: [Option<HWND>; 2],
    hooks: Vec<HWINEVENTHOOK>,
    order: ShellOrder,
    settling: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with(work: impl FnOnce(&mut State)) {
    STATE.with(|cell| {
        if let Ok(mut state) = cell.try_borrow_mut()
            && let Some(state) = state.as_mut()
        {
            work(state);
        }
    });
}

/// A running watch. Dropping it ends its thread.
#[derive(Debug)]
pub struct BehindWatch {
    thread: u32,
    place: Arc<Mutex<Rect>>,
}

impl BehindWatch {
    /// Watches what is behind `place` (physical pixels). `None` when there
    /// is no thread for it: then a change is never told.
    pub fn start(place: Rect, changed: Changed) -> Option<Self> {
        let place = Arc::new(Mutex::new(place));
        let shared = Arc::clone(&place);
        let (ready, started) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("behind".into())
            .spawn(move || run(shared, changed, &ready));
        if let Err(err) = thread {
            warn!(%err, "behind: no thread, so a change behind is not told");
            return None;
        }
        let thread = started.recv().ok()?;
        Some(Self { thread, place })
    }

    /// The place moved or changed size.
    pub fn set_place(&self, place: Rect) {
        *self.place.lock().unwrap_or_else(PoisonError::into_inner) = place;
        self.post(LOOK);
    }

    fn post(&self, message: u32) {
        // SAFETY: plain values; an id of a thread that ended just fails.
        let _ = unsafe { PostThreadMessageW(self.thread, message, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for BehindWatch {
    fn drop(&mut self) {
        self.post(WM_QUIT);
    }
}

fn run(place: Arc<Mutex<Rect>>, changed: Changed, ready: &mpsc::Sender<u32>) {
    let mut msg = MSG::default();
    // SAFETY: gives this thread its message queue, so nothing posted from
    // here on is lost; `msg` is a valid out-pointer.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE) };
    STATE.set(Some(State {
        place,
        changed,
        followed: [None; 2],
        hooks: Vec::new(),
        order: ShellOrder::hear(EVENT_OBJECT_REORDER, Some(on_event)),
        settling: false,
    }));
    let everywhere: Vec<_> = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ]
    .into_iter()
    .filter_map(|(min, max)| hook(min, max, 0))
    .collect();
    // SAFETY: takes no arguments.
    let _ = ready.send(unsafe { GetCurrentThreadId() });
    with(look);
    // SAFETY: a standard message loop on this thread.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        match msg.message {
            WM_TIMER if msg.hwnd.is_invalid() => {
                // SAFETY: the thread timer that just fired, ours.
                let _ = unsafe { KillTimer(None, msg.wParam.0) };
                with(|state| {
                    state.settling = false;
                    look(state);
                    (state.changed)();
                });
            }
            LOOK => with(look),
            // SAFETY: `msg` came from GetMessageW. This is what delivers the
            // window events.
            _ => drop(unsafe { DispatchMessageW(&raw const msg) }),
        }
    }
    with(|state| follow(state, [None; 2]));
    unhook(everywhere);
    STATE.set(None);
}

fn hook(min: u32, max: u32, thread: u32) -> Option<HWINEVENTHOOK> {
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
    // out-of-context hooks need no DLL and call back on this thread.
    let hook = unsafe { SetWinEventHook(min, max, None, Some(on_event), 0, thread, flags) };
    if hook.is_invalid() {
        debug!(min, max, "behind: a window event hook failed");
        return None;
    }
    Some(hook)
}

fn unhook(hooks: Vec<HWINEVENTHOOK>) {
    for hook in hooks {
        // SAFETY: each came from SetWinEventHook on this thread and is
        // removed once.
        let _ = unsafe { UnhookWinEvent(hook) };
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if is_new_order(event, hwnd) {
        with(stirred);
        return;
    }
    // The caret and the pointer move too, and so do buttons in a window.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed() {
        return;
    }
    with(|state| {
        if event == EVENT_SYSTEM_FOREGROUND {
            state.order.follow();
        }
        let one_window = (EVENT_OBJECT_DESTROY..=EVENT_OBJECT_HIDE).contains(&event)
            || event == EVENT_OBJECT_LOCATIONCHANGE;
        if !one_window || state.followed.contains(&Some(hwnd)) {
            stirred(state);
        }
    });
}

/// Something changed: told now, the first time, and once more when the
/// windows have settled (a window that is being dragged tells of each
/// step; they are one change).
fn stirred(state: &mut State) {
    if !state.settling {
        (state.changed)();
        // SAFETY: a thread timer (no window, no callback), stopped when it
        // fires.
        state.settling = unsafe { SetTimer(None, 0, SETTLE_MS, None) } != 0;
    }
}

/// The topmost app window that shares any of the screen with `place`, and
/// its frame: what a watch on `place` follows. None under the desktop, as
/// Win+D has them: nobody sees those (KD-461). For whoever must know
/// whether it is still the same one (`glass::Behind`).
#[must_use]
pub fn under(place: Rect) -> Option<(isize, Rect)> {
    windows_over_desktop().into_iter().find_map(|hwnd| {
        if !apps::is_open_app_window(hwnd) {
            return None;
        }
        let frame = frame_bounds(hwnd).filter(|frame| meets(*frame, place))?;
        Some((hwnd.0 as isize, frame))
    })
}

/// Where the window `hwnd` is on the screen, while it shows.
#[must_use]
pub fn place_of(hwnd: HWND) -> Option<Rect> {
    let mut place = RECT::default();
    // SAFETY: a plain query on a window handle; a stale one is not visible.
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return None;
    }
    // SAFETY: `place` is a valid out-pointer; Windows checks the handle.
    unsafe { GetWindowRect(hwnd, &raw mut place) }.ok()?;
    Some(from_win(place))
}

/// Whether the user has a window in hand now, to move or size it.
#[must_use]
pub fn window_in_hand() -> bool {
    let mut info = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: thread 0 is the one in front; `info` has its size set.
    unsafe { GetGUIThreadInfo(0, &raw mut info) }.is_ok() && info.flags.contains(GUI_INMOVESIZE)
}

/// How long ago the user's last input was, with any device; none where
/// Windows doesn't say.
#[must_use]
pub fn idle() -> Duration {
    let mut info = LASTINPUTINFO {
        cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).unwrap_or(0),
        dwTime: 0,
    };
    // SAFETY: `info` is a local one with its size set.
    if !unsafe { GetLastInputInfo(&raw mut info) }.as_bool() {
        return Duration::ZERO;
    }
    // SAFETY: takes no arguments. Both are milliseconds that wrap together.
    let now = unsafe { GetTickCount() };
    Duration::from_millis(now.wrapping_sub(info.dwTime).into())
}

/// Follows the window that is under the place now, and the one in front: it
/// can be snapped or dragged over that one (KD-470).
fn look(state: &mut State) {
    let place = *state.place.lock().unwrap_or_else(PoisonError::into_inner);
    let under = under(place).map(|(handle, _)| HWND(handle as *mut core::ffi::c_void));
    // SAFETY: takes no arguments.
    let front = unsafe { GetForegroundWindow() };
    let front = (!front.is_invalid()).then_some(front);
    follow(state, [under, front.filter(|_| front != under)]);
}

/// Whether `frame` and `place` share any of the screen.
fn meets(frame: Rect, place: Rect) -> bool {
    frame.left < place.right
        && place.left < frame.right
        && frame.top < place.bottom
        && place.top < frame.bottom
}

/// Hears the moves of `targets` instead of the windows followed so far.
fn follow(state: &mut State, targets: [Option<HWND>; 2]) {
    if state.followed == targets {
        return;
    }
    unhook(std::mem::take(&mut state.hooks));
    state.followed = targets;
    let mut threads: Vec<u32> = targets
        .into_iter()
        .flatten()
        // SAFETY: plain query on a window handle; a stale one reads 0.
        .map(|hwnd| unsafe { GetWindowThreadProcessId(hwnd, None) })
        // 0 would hear every program.
        .filter(|thread| *thread != 0)
        .collect();
    threads.dedup();
    for thread in threads {
        let hooks = [
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
        ]
        .map(|(min, max)| hook(min, max, thread));
        state.hooks.extend(hooks.into_iter().flatten());
    }
}
