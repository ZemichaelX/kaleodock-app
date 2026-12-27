//! Hears the pointer at the screen's edge while the dock is hidden, from
//! Windows itself.
//!
//! The hidden dock keeps a clear strip at the edge, and its page says that
//! the pointer has come to it. Once in some 170 times on the test machines
//! the page said nothing of a pointer that jumped there and then lay still,
//! and the dock stayed away until it moved again (KD-473): no dock, and no
//! taskbar. So Windows' own word on the pointer counts as well: it raises
//! an event each time the pointer has moved, whoever's window it is on.
//!
//! One thread, made with the first hide and asleep from then on. It listens
//! only while there is a strip to look at. It asks again by itself in one
//! case: the pointer lies on the strip and another window has it there, or a
//! button is held. When that window goes nothing need move, so no event
//! comes. It ends with the pointer's next move off the strip.

use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE, GA_ROOT, GetAncestor, GetMessageW, KillTimer,
    MSG, OBJID_CURSOR, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer,
    WINEVENT_OUTOFCONTEXT, WM_APP, WM_QUIT, WM_TIMER, WindowFromPoint,
};
use windows::core::{Error, Result};

use super::popup;
use crate::appbar::Rect;
use crate::autohide::REVEAL_REST;

/// How often it looks again while something else has the pointer on the
/// strip.
const AGAIN_MS: u32 = 250;

/// Posted to the thread when there is another strip, or none.
const LOOK: u32 = WM_APP + 0x47;

struct State {
    strip: Arc<Mutex<Option<Rect>>>,
    /// The dock's window, by handle.
    dock: isize,
    notify: Box<dyn Fn() + Send>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// The strip listened for now, so a move elsewhere costs a comparison.
    static STRIP: Cell<Option<Rect>> = const { Cell::new(None) };
    static TOLD: Cell<Option<Instant>> = const { Cell::new(None) };
    /// The timer that looks again, or 0.
    static AGAIN: Cell<usize> = const { Cell::new(0) };
}

/// The watch. Dropping it ends its thread.
#[derive(Debug)]
pub struct EdgePointer {
    thread: u32,
    strip: Arc<Mutex<Option<Rect>>>,
}

impl EdgePointer {
    /// `notify` hears, on the watch's own thread, that the pointer is on the
    /// strip ([`Self::watch`]) and that it is `dock`'s window Windows finds
    /// there. Again at most once in [`REVEAL_REST`] while it moves there.
    ///
    /// # Errors
    /// No thread.
    pub fn start(dock: HWND, notify: impl Fn() + Send + 'static) -> Result<Self> {
        let strip = Arc::new(Mutex::new(None));
        let state = State {
            strip: Arc::clone(&strip),
            dock: dock.0 as isize,
            notify: Box::new(notify),
        };
        let (ready, started) = mpsc::channel();
        std::thread::Builder::new()
            .name("edge-pointer".into())
            .spawn(move || run(state, &ready))
            .map_err(|err| Error::new(E_FAIL, err.to_string()))?;
        let thread = started
            .recv()
            .map_err(|err| Error::new(E_FAIL, err.to_string()))?;
        Ok(Self { thread, strip })
    }

    /// The strip the hidden dock keeps on screen (physical pixels), or none
    /// while it is not hidden: then nothing is listened for. A pointer that
    /// lies on a new strip already is told at once.
    pub fn watch(&self, strip: Option<Rect>) {
        let mut was = self.strip.lock().unwrap_or_else(PoisonError::into_inner);
        if *was != strip {
            *was = strip;
            self.post(LOOK);
        }
    }

    fn post(&self, message: u32) {
        // SAFETY: plain values; an id of a thread that ended just fails.
        let _ = unsafe { PostThreadMessageW(self.thread, message, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for EdgePointer {
    fn drop(&mut self) {
        self.post(WM_QUIT);
    }
}

fn run(state: State, ready: &mpsc::Sender<u32>) {
    let mut msg = MSG::default();
    // SAFETY: gives this thread its message queue, so nothing posted from
    // here on is lost; `msg` is a valid out-pointer.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE) };
    STATE.set(Some(state));
    // SAFETY: takes no arguments.
    let _ = ready.send(unsafe { GetCurrentThreadId() });
    let mut hook: Option<HWINEVENTHOOK> = None;
    // SAFETY: a standard message loop on this thread.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
        if msg.message == LOOK {
            take_up(&mut hook);
        } else if msg.message == WM_TIMER {
            look();
        } else {
            // SAFETY: `msg` came from GetMessageW. This is what delivers
            // the pointer's moves.
            unsafe { DispatchMessageW(&raw const msg) };
        }
    }
    unhook(&mut hook);
    STATE.set(None);
}

/// Listens while there is a strip, and looks at once where it is a new one.
fn take_up(hook: &mut Option<HWINEVENTHOOK>) {
    let strip = STATE.with_borrow(|state| {
        let state = state.as_ref()?;
        *state.strip.lock().unwrap_or_else(PoisonError::into_inner)
    });
    STRIP.set(strip);
    TOLD.set(None);
    if strip.is_none() {
        unhook(hook);
        look_again(false);
        return;
    }
    if hook.is_none() {
        // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
        // out of context, it needs no DLL and is called back on this thread.
        let new = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if new.is_invalid() {
            tracing::warn!("dock: Windows doesn't tell where the pointer is; only the page does");
        } else {
            *hook = Some(new);
        }
    }
    look();
}

fn unhook(hook: &mut Option<HWINEVENTHOOK>) {
    if let Some(hook) = hook.take() {
        // SAFETY: from SetWinEventHook on this thread, removed once.
        let _ = unsafe { UnhookWinEvent(hook) };
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if object == OBJID_CURSOR.0 {
        look();
    }
}

/// Tells of the pointer if it is on the strip, and the strip is the dock's
/// to take it: no window over it, and no button held, as while a window is
/// dragged past the edge. A dragged file is told by `drag_hold`.
fn look() {
    let Some(strip) = STRIP.get() else {
        return;
    };
    let (x, y) = popup::pointer();
    if !strip.contains(x, y) {
        TOLD.set(None);
        look_again(false);
        return;
    }
    if TOLD.get().is_some_and(|told| told.elapsed() < REVEAL_REST) {
        return;
    }
    let told = !pressed()
        && STATE.with_borrow(|state| {
            let Some(state) = state.as_ref() else {
                return false;
            };
            let ours = window_at(x, y) == state.dock;
            if ours {
                TOLD.set(Some(Instant::now()));
                (state.notify)();
            }
            ours
        });
    look_again(!told);
}

/// Looks again in [`AGAIN_MS`] and from then on, or no longer.
fn look_again(on: bool) {
    let timer = AGAIN.get();
    if on && timer == 0 {
        // SAFETY: a timer of this thread, without a window: its message
        // comes to `run`.
        AGAIN.set(unsafe { SetTimer(None, 0, AGAIN_MS, None) });
    } else if !on && timer != 0 {
        // SAFETY: the timer made above, on this thread.
        let _ = unsafe { KillTimer(None, timer) };
        AGAIN.set(0);
    }
}

fn pressed() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .into_iter()
        // SAFETY: a plain query with a key's number.
        .any(|button| unsafe { GetAsyncKeyState(i32::from(button.0)) } < 0)
}

/// The window Windows gives the pointer to at `x`, `y`, by its handle.
fn window_at(x: i32, y: i32) -> isize {
    // SAFETY: a plain query with a point by value.
    let found = unsafe { WindowFromPoint(POINT { x, y }) };
    // SAFETY: plain query on a window handle; a stale one reads null.
    let root = unsafe { GetAncestor(found, GA_ROOT) };
    root.0 as isize
}
