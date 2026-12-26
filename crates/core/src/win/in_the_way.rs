//! Watches for a window over the dock's place, for "Hide the dock: when a
//! window is in the way".
//!
//! One thread, only while someone watches, asleep until Windows says a
//! window changed: moved, sized, opened, hidden, closed, minimised,
//! restored, cloaked (another virtual desktop), or another one in front, or
//! that the desktop was lifted over all of them or put back (Win+D).
//! Nothing polls. How often it looks while windows move is
//! `crate::in_the_way`'s.
//!
//! The Island runs one too, on its own place (KD-419). That one waits
//! until a window the user drags or sizes has been let go
//! ([`InTheWay::start_at_rest`]): it decides when the move has ended, never
//! in between.
//!
//! Unlike `cover`, it must hear every program's moves, as any window may
//! reach the dock. Most of what comes that way is the pointer, the caret
//! and the parts of windows, which cost a comparison each.

use std::cell::RefCell;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use tracing::debug;
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER, EVENT_OBJECT_UNCLOAKED,
    EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GA_ROOT,
    GetAncestor, GetMessageW, KillTimer, MSG, OBJID_WINDOW, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_QUIT,
    WM_TIMER,
};
use windows::core::{Error, Result};

use super::apps;
use super::peek_scene::frame_bounds;
use super::shell_order::{ShellOrder, is_new_order};
use crate::appbar::Rect;
use crate::in_the_way::{Next, Pace};

/// Posted to the thread to look again.
const LOOK: u32 = WM_APP + 0x44;

/// What is listened for. Shown, hidden and closed are one range: a program
/// that is ended closes its windows without hiding them first.
const EVENTS: [(u32, u32); 6] = [
    (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
    (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
    (EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_DESKTOPSWITCH),
];

/// The user takes hold of a window to move or size it, and lets it go.
const HELD: (u32, u32) = (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND);

type Notify = Box<dyn Fn(bool) + Send>;

struct State {
    glass: Arc<Mutex<Rect>>,
    notify: Notify,
    over: bool,
    pace: Pace,
    /// The one timer that runs, or 0.
    timer: usize,
    /// Nothing is looked at while the user holds a window
    /// ([`InTheWay::start_at_rest`]).
    at_rest: bool,
    /// The window the user holds now, or 0.
    held: isize,
    order: ShellOrder,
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
pub struct InTheWay {
    thread: u32,
    glass: Arc<Mutex<Rect>>,
}

impl InTheWay {
    /// Watches `glass`, the dock's box on screen (physical pixels). `notify`
    /// hears, on the watch's own thread, whether a window overlaps it each
    /// time that changes, and nothing at first unless one does already.
    ///
    /// # Errors
    /// No thread, or Windows refused one of the events. Then nothing runs.
    pub fn start(glass: Rect, notify: impl Fn(bool) + Send + 'static) -> Result<Self> {
        Self::begin(glass, Box::new(notify), false, false)
    }

    /// As [`Self::start`], for a place that decides only once a window has
    /// come to rest: while the user drags or sizes one, nothing is looked
    /// at, and there is one look when it is let go. `over` is what the one
    /// who starts it holds for true ([`over_now`]): `notify` hears of every
    /// change from there, also of one before the watch's own first look.
    ///
    /// # Errors
    /// As [`Self::start`].
    pub fn start_at_rest(
        glass: Rect,
        over: bool,
        notify: impl Fn(bool) + Send + 'static,
    ) -> Result<Self> {
        Self::begin(glass, Box::new(notify), true, over)
    }

    fn begin(glass: Rect, notify: Notify, at_rest: bool, over: bool) -> Result<Self> {
        let glass = Arc::new(Mutex::new(glass));
        let shared = Arc::clone(&glass);
        let (ready, started) = mpsc::channel();
        std::thread::Builder::new()
            .name("in-the-way".into())
            .spawn(move || run(shared, notify, at_rest, over, &ready))
            .map_err(|err| Error::new(E_FAIL, err.to_string()))?;
        let thread = started
            .recv()
            .map_err(|err| Error::new(E_FAIL, err.to_string()))??;
        Ok(Self { thread, glass })
    }

    /// The dock moved or changed size.
    pub fn set_glass(&self, glass: Rect) {
        let mut was = self.glass.lock().unwrap_or_else(PoisonError::into_inner);
        if *was != glass {
            *was = glass;
            self.post(LOOK);
        }
    }

    fn post(&self, message: u32) {
        // SAFETY: plain values; an id of a thread that ended just fails.
        let _ = unsafe { PostThreadMessageW(self.thread, message, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for InTheWay {
    fn drop(&mut self) {
        self.post(WM_QUIT);
    }
}

fn run(
    glass: Arc<Mutex<Rect>>,
    notify: Notify,
    at_rest: bool,
    over: bool,
    ready: &mpsc::Sender<Result<u32>>,
) {
    let mut msg = MSG::default();
    // SAFETY: gives this thread its message queue, so nothing posted from
    // here on is lost; `msg` is a valid out-pointer.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE) };
    STATE.set(Some(State {
        glass,
        notify,
        over,
        pace: Pace::default(),
        timer: 0,
        at_rest,
        held: 0,
        order: ShellOrder::hear(EVENT_OBJECT_REORDER, Some(on_event)),
    }));
    let mut hooks = Vec::new();
    for (min, max) in EVENTS.into_iter().chain(at_rest.then_some(HELD)) {
        match hook(min, max) {
            Ok(hook) => hooks.push(hook),
            Err(err) => {
                unhook(hooks);
                STATE.set(None);
                let _ = ready.send(Err(err));
                return;
            }
        }
    }
    // SAFETY: takes no arguments.
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));
    with(changed);
    // SAFETY: a standard message loop on this thread.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
        match msg.message {
            WM_TIMER if msg.hwnd.is_invalid() => with(|state| {
                if msg.wParam.0 == state.timer {
                    stop_timer(state);
                    let next = state.pace.rang(Instant::now());
                    follow(state, next);
                }
            }),
            LOOK => with(changed),
            // SAFETY: `msg` came from GetMessageW. This is what delivers the
            // window events.
            _ => drop(unsafe { DispatchMessageW(&raw const msg) }),
        }
    }
    with(stop_timer);
    unhook(hooks);
    STATE.set(None);
}

fn hook(min: u32, max: u32) -> Result<HWINEVENTHOOK> {
    // Our own windows never count, so their moves aren't heard either.
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
    // out-of-context hooks need no DLL and call back on this thread.
    let hook = unsafe { SetWinEventHook(min, max, None, Some(on_event), 0, 0, flags) };
    if hook.is_invalid() {
        return Err(Error::new(E_FAIL, "a window event hook was refused"));
    }
    Ok(hook)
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
        with(changed);
        return;
    }
    // The caret and the pointer move too. A switch of desktops names none.
    if event != EVENT_SYSTEM_DESKTOPSWITCH
        && (object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed())
    {
        return;
    }
    // Parts of a window move while it scrolls or plays. One that is gone by
    // now has no root, so only moves are told apart by it.
    // SAFETY: plain query on a window handle; a stale one reads null.
    if event == EVENT_OBJECT_LOCATIONCHANGE && unsafe { GetAncestor(hwnd, GA_ROOT) } != hwnd {
        return;
    }
    let window = hwnd.0 as isize;
    if event == EVENT_SYSTEM_MOVESIZESTART {
        with(|state| state.held = window);
        return;
    }
    with(|state| {
        // Let go. Or it will never be: the held window is gone, or another
        // one has come to the front in its place.
        let gone = (EVENT_OBJECT_DESTROY..=EVENT_OBJECT_HIDE).contains(&event);
        let let_go = event == EVENT_SYSTEM_MOVESIZEEND
            || (gone && window == state.held)
            || (event == EVENT_SYSTEM_FOREGROUND && window != state.held);
        if let_go {
            state.held = 0;
        }
        if event == EVENT_SYSTEM_FOREGROUND {
            state.order.follow();
        }
    });
    with(changed);
}

fn changed(state: &mut State) {
    // Held, it moves many times before it rests: its last place counts.
    if state.at_rest && state.held != 0 {
        return;
    }
    let next = state.pace.changed(Instant::now());
    follow(state, next);
}

fn follow(state: &mut State, next: Next) {
    if let Some(wait) = next.wait {
        stop_timer(state);
        let ms = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: a thread timer (no window, no callback), stopped when it
        // fires, is replaced, or the watch ends.
        state.timer = unsafe { SetTimer(None, 0, ms, None) };
    }
    // A look that was due when the user took hold of a window waits with
    // the rest: letting go brings one.
    if next.look && !(state.at_rest && state.held != 0) {
        look(state);
    }
}

fn stop_timer(state: &mut State) {
    let timer = std::mem::take(&mut state.timer);
    if timer != 0 {
        // SAFETY: a timer of this thread, stopped once.
        let _ = unsafe { KillTimer(None, timer) };
    }
}

/// Whether a window of another program is over `glass` (physical pixels)
/// right now: one look, for a watch's owner that must know before the
/// watch has had its first.
/// For the Island's place ([`InTheWay::start_at_rest`]), where a wholly
/// clear window counts for nothing.
#[must_use]
pub fn over_now(glass: Rect) -> bool {
    over(&apps::windows_in_the_way(std::process::id()), glass, true) > 0
}

/// How many of `windows` are over `glass`. `seen_only`: a window of which
/// nothing can be seen is left out (the Island's rule; the dock's is as it
/// was).
fn over(windows: &[HWND], glass: Rect, seen_only: bool) -> usize {
    windows
        .iter()
        .filter(|hwnd| !(seen_only && apps::wholly_clear(**hwnd)))
        // What Windows draws: the plain rectangle has an invisible border,
        // and a maximised window beside the dock would reach over it.
        .filter_map(|hwnd| frame_bounds(*hwnd))
        .filter(|frame| frame.intersection(&glass).is_some())
        .count()
}

fn look(state: &mut State) {
    let glass = *state.glass.lock().unwrap_or_else(PoisonError::into_inner);
    let began = Instant::now();
    let windows = apps::windows_in_the_way(std::process::id());
    let over = over(&windows, glass, state.at_rest);
    if (over > 0) != state.over {
        state.over = over > 0;
        let ms = began.elapsed().as_millis();
        debug!(over, of = windows.len(), ms, "in the way: changed");
        (state.notify)(state.over);
    }
}
