//! Giving the keyboard to one of our web view windows without ever holding
//! the UI thread (KD-334).
//!
//! The page's own window belongs to `WebView2`'s browser process, and a
//! child window on another thread shares its input queue with ours: giving
//! it the keyboard sends it messages and waits for the answers. A browser
//! busy drawing the panel that just opened then holds the whole dock. So
//! [`take`] first asks that window for a sign of life, without waiting
//! ([`SendMessageCallbackW`]), and hands the keyboard over only once it has
//! answered. Where Windows says no, the next try comes from a timer, never
//! after a sleep.
//!
//! [`watch_focus`] keeps the window library out of it. Each time a window
//! of ours gets the focus, `tao` asks Windows for the state of all 256 keys,
//! one by one, and builds a table of the keyboard layout the first time it
//! meets one, all to report keys that no page of ours listens to: the web
//! view has the keyboard. Where each of those calls takes long (a program
//! that watches the keyboard can sit in every one), that alone is a quarter
//! of a second, each time the focus passes through the window.

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use tracing::{debug, warn};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetWindowThreadProcessId, SendMessageCallbackW, WM_DESTROY, WM_KILLFOCUS,
    WM_NCDESTROY, WM_NULL, WM_SETFOCUS,
};
use windows::core::BOOL;

use super::popup;

/// How a handover went. The times are for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Took {
    /// Windows gave the window the keyboard.
    pub agreed: bool,
    /// The page was given the focus on the way ([`watch_focus`]): asking
    /// for it once more would only wait for the browser again.
    pub page_has_it: bool,
    pub tries: u32,
    /// How long the browser took to answer. Our thread was free meanwhile.
    pub waited: Duration,
    /// The longest one try held this thread.
    pub held: Duration,
    /// From the ask to the end.
    pub total: Duration,
}

/// The tries after the first one Windows refuses, and the wait between
/// them (as [`popup::take_foreground`], which sleeps instead).
const TRIES: u32 = 5;
const RETRY_GAP: Duration = Duration::from_millis(15);
/// The timer of the next try ("KDHO").
const RETRY_TIMER: usize = 0x4B44_484F;

struct Waiting {
    hwnd: HWND,
    turn: usize,
    /// The handover is still wanted (its panel is still open).
    wanted: Box<dyn Fn() -> bool>,
    done: Box<dyn FnOnce(Took)>,
    asked: Instant,
    took: Took,
}

struct State {
    /// The last handover's number: the answer to an older one is ignored.
    turn: usize,
    waiting: Option<Waiting>,
    /// How often a page was given the focus by [`watch_focus`].
    moved: u32,
}

thread_local! {
    /// Never cleared at the thread's end: a window can still get a message
    /// then, and what is in here may not be let go of that late (KD-322).
    static STATE: ManuallyDrop<RefCell<State>> =
        const { ManuallyDrop::new(RefCell::new(State { turn: 0, waiting: None, moved: 0 })) };
}

fn with_state<R>(work: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|state| work(&mut state.borrow_mut()))
}

/// Gives `hwnd`, a web view window of this thread, the keyboard as soon as
/// its browser answers: nearly always within a millisecond or two. `wanted`
/// is asked before each try, and once it says no nothing more happens;
/// `done` hears how it went. A newer call takes the place of one still
/// waiting. Never waits itself.
pub fn take(hwnd: HWND, wanted: Box<dyn Fn() -> bool>, done: Box<dyn FnOnce(Took)>) {
    popup::stop_soon(hwnd, RETRY_TIMER);
    let turn = with_state(|state| {
        state.turn = state.turn.wrapping_add(1);
        state.waiting = Some(Waiting {
            hwnd,
            turn: state.turn,
            wanted,
            done,
            asked: Instant::now(),
            took: Took::default(),
        });
        state.turn
    });
    let Some(page) = foreign_child(hwnd) else {
        // No page in there yet, so no other thread to wait for.
        answered(turn);
        return;
    };
    // SAFETY: a message without content to a window that may be another
    // process's; the callback is a plain function, and Windows calls it from
    // this thread's own message loop.
    let asked = unsafe {
        SendMessageCallbackW(
            page,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            Some(page_answered),
            turn,
        )
    };
    if let Err(err) = asked {
        debug!(%err, "handoff: the page's window could not be asked");
        answered(turn);
    }
}

unsafe extern "system" fn page_answered(_hwnd: HWND, _msg: u32, turn: usize, _result: LRESULT) {
    answered(turn);
}

/// The browser answered handover `turn`: the first try, if it is still the
/// one going on.
fn answered(turn: usize) {
    let current = with_state(|state| {
        let waiting = state.waiting.as_mut().filter(|one| one.turn == turn)?;
        waiting.took.waited = waiting.asked.elapsed();
        Some(())
    });
    if current.is_some() {
        step();
    }
}

unsafe extern "system" fn try_again(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    step();
}

/// One try. Nothing of ours is borrowed meanwhile: giving a window the
/// keyboard calls our window procedures from inside.
fn step() {
    let Some(mut waiting) = with_state(|state| state.waiting.take()) else {
        return;
    };
    if !(waiting.wanted)() {
        debug!("handoff: no longer wanted");
        return;
    }
    let moved = moved();
    let started = Instant::now();
    waiting.took.agreed = popup::ask_foreground(waiting.hwnd);
    let held = started.elapsed();
    waiting.took.tries += 1;
    waiting.took.held = waiting.took.held.max(held);
    waiting.took.page_has_it |= self::moved() != moved;
    debug!(
        agreed = waiting.took.agreed,
        tries = waiting.took.tries,
        waited_us = micros(waiting.took.waited),
        foreground_us = micros(held),
        "handoff: tried"
    );
    if !waiting.took.agreed && waiting.took.tries < TRIES {
        let hwnd = waiting.hwnd;
        // A handover asked for from inside this try is newer: it stays.
        let kept = with_state(|state| {
            let free = state.waiting.is_none();
            if free {
                state.waiting = Some(waiting);
            }
            free
        });
        if kept {
            popup::run_after(hwnd, RETRY_TIMER, RETRY_GAP, Some(try_again));
        }
        return;
    }
    waiting.took.total = waiting.asked.elapsed();
    (waiting.done)(waiting.took);
}

fn moved() -> u32 {
    with_state(|state| state.moved)
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// The first window inside `hwnd` that another thread made: the page's, of
/// the browser process. (Windows lists a window before the ones inside it,
/// so the GPU process's, which is inside the page's, comes later.)
fn foreign_child(hwnd: HWND) -> Option<HWND> {
    unsafe extern "system" fn look(child: HWND, found: LPARAM) -> BOOL {
        // SAFETY: no arguments, no preconditions.
        let ours = unsafe { GetCurrentThreadId() };
        // SAFETY: a plain query on a window handle; gone gives 0.
        let theirs = unsafe { GetWindowThreadProcessId(child, None) };
        if theirs == 0 || theirs == ours {
            return true.into();
        }
        // SAFETY: `found` points to the caller's local for the whole call.
        if let Some(found) = unsafe { (found.0 as *mut Option<HWND>).as_mut() } {
            *found = Some(child);
        }
        false.into()
    }
    let mut found: Option<HWND> = None;
    // SAFETY: the callback is only called during the call, and `found`
    // outlives it.
    let _ = unsafe {
        EnumChildWindows(
            Some(hwnd),
            Some(look),
            LPARAM(std::ptr::from_mut(&mut found) as isize),
        )
    };
    found
}

/// Gives the page of a window the focus. Returns whether it did.
pub type FocusPage = fn(HWND) -> bool;
/// The window is going: what was kept for it can go too.
pub type Gone = fn(HWND);

/// What [`watch_focus`] calls. One for the whole program, so a pointer to
/// it can go with the subclass.
#[derive(Debug, Clone, Copy)]
pub struct Focus {
    pub page: FocusPage,
    pub gone: Gone,
}

const FOCUS_SUBCLASS: usize = 0x4B44_464F; // "KDFO"

/// From now on the focus goes from `hwnd` (ours) straight to its page, once,
/// and the window library hears nothing of it (see the top of this file).
/// Call it after the web view is made: the last subclass is asked first.
pub fn watch_focus(hwnd: HWND, focus: &'static Focus) -> bool {
    // SAFETY: `focus` lives for the program; the subclass is removed with
    // the window.
    unsafe {
        SetWindowSubclass(
            hwnd,
            Some(focus_proc),
            FOCUS_SUBCLASS,
            std::ptr::from_ref(focus) as usize,
        )
    }
    .as_bool()
}

unsafe extern "system" fn focus_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: `data` is the `&'static Focus` given to `watch_focus`.
    let focus = unsafe { &*(data as *const Focus) };
    match msg {
        WM_SETFOCUS => {
            let started = Instant::now();
            if (focus.page)(hwnd) {
                with_state(|state| state.moved = state.moved.wrapping_add(1));
                debug!(page_us = micros(started.elapsed()), "handoff: to the page");
                return LRESULT(0);
            }
            warn!("handoff: the page did not take the focus; the window library tries");
        }
        // The library never heard of the focus, so there is nothing to tell.
        WM_KILLFOCUS => return LRESULT(0),
        WM_DESTROY => (focus.gone)(hwnd),
        WM_NCDESTROY => {
            // SAFETY: last message: unhook.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(focus_proc), FOCUS_SUBCLASS) };
        }
        _ => {}
    }
    // SAFETY: Windows passes our arguments through unchanged.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "tests")]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::mpsc;

    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE,
        PeekMessageW, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW, WS_CHILD, WS_POPUP,
    };
    use windows::core::w;

    use super::*;

    thread_local! {
        /// The windows whose focus the window library (here: the class's own
        /// procedure) heard of. This thread's only: the tests run side by
        /// side.
        static LIBRARY: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
        static PAGE: Cell<u32> = const { Cell::new(0) };
        static GONE: Cell<u32> = const { Cell::new(0) };
    }

    unsafe extern "system" fn library(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_SETFOCUS || msg == WM_KILLFOCUS {
            LIBRARY.with_borrow_mut(|heard| heard.push(hwnd));
        }
        // SAFETY: Windows passes our arguments through unchanged.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn window(style: WINDOW_STYLE, parent: Option<HWND>) -> HWND {
        let class = WNDCLASSW {
            lpfnWndProc: Some(library),
            lpszClassName: w!("KaleoHandoffTest"),
            ..Default::default()
        };
        // SAFETY: a valid class; the second registration just fails.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: plain values; the class is registered.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("KaleoHandoffTest"),
                w!(""),
                style,
                0,
                0,
                10,
                10,
                parent,
                None,
                None,
                None,
            )
        }
        .expect("a window")
    }

    fn close(hwnd: HWND) {
        // SAFETY: our own window, on its own thread.
        unsafe { DestroyWindow(hwnd) }.expect("closed");
    }

    /// Runs this thread's messages until `done` says so. The longest one
    /// message took, or `None` if it never came.
    fn pump(done: impl Fn() -> bool) -> Option<Duration> {
        let started = Instant::now();
        let mut longest = Duration::ZERO;
        while !done() {
            if started.elapsed() > Duration::from_secs(10) {
                return None;
            }
            let turn = Instant::now();
            let mut msg = MSG::default();
            // SAFETY: a valid out-pointer; this thread's own messages.
            if unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                // SAFETY: a message Windows just gave us.
                unsafe { DispatchMessageW(&raw const msg) };
            }
            longest = longest.max(turn.elapsed());
            std::thread::sleep(Duration::from_millis(1));
        }
        Some(longest)
    }

    /// A page's window inside `parent`, made by a thread of its own that
    /// then hears nothing for `busy`, as a browser drawing a panel does.
    fn busy_page(parent: HWND, busy: Duration) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (made, is_made) = mpsc::channel();
        let (end, ended) = mpsc::channel::<()>();
        let parent = parent.0 as usize;
        std::thread::spawn(move || {
            let child = window(WS_CHILD, Some(HWND(parent as *mut _)));
            made.send(()).ok();
            std::thread::sleep(busy);
            pump(|| ended.try_recv() != Err(mpsc::TryRecvError::Empty));
            close(child);
        });
        (is_made, end)
    }

    #[test]
    fn the_focus_goes_to_the_page_and_the_library_hears_nothing() {
        static FOCUS: Focus = Focus {
            page: |_| {
                PAGE.set(PAGE.get() + 1);
                true
            },
            gone: |_| {
                GONE.set(GONE.get() + 1);
            },
        };
        let plain = window(WS_POPUP, None);
        // SAFETY: our own window.
        unsafe { SetFocus(Some(plain)) }.ok();
        let heard = |window| LIBRARY.with_borrow(|heard| heard.contains(&window));
        assert!(heard(plain), "it hears of a window nobody watches");

        let ours = window(WS_POPUP, None);
        assert!(watch_focus(ours, &FOCUS));
        // SAFETY: our own window.
        unsafe { SetFocus(Some(ours)) }.ok();
        assert!(PAGE.get() > 0, "the page gets it");
        // SAFETY: our own window.
        unsafe { SetFocus(Some(plain)) }.ok();
        assert!(!heard(ours), "neither that it came nor that it went");
        close(ours);
        assert_eq!(GONE.get(), 1);
        close(plain);
    }

    #[test]
    fn a_busy_page_never_holds_this_thread() {
        const BUSY: Duration = Duration::from_millis(600);
        let parent = window(WS_POPUP, None);
        let (made, _end) = busy_page(parent, BUSY);
        assert!(pump(|| made.try_recv().is_ok()).is_some());
        assert!(foreign_child(parent).is_some());

        let went: Rc<Cell<Option<Took>>> = Rc::default();
        let result = went.clone();
        let asked = Instant::now();
        take(
            parent,
            Box::new(|| true),
            Box::new(move |took| result.set(Some(took))),
        );
        assert!(asked.elapsed() < BUSY / 4, "the ask itself doesn't wait");
        assert_eq!(went.get(), None, "nothing is tried while the page is busy");
        let longest = pump(|| went.get().is_some()).expect("it is handed over once it answers");
        let took = went.get().unwrap_or_default();
        assert!(took.waited > BUSY / 2, "{took:?}");
        assert!(took.held < BUSY / 4, "{took:?}");
        assert!(longest < BUSY / 4, "{longest:?} {took:?}");
        close(parent);
    }

    #[test]
    fn a_newer_handover_and_a_closed_panel_end_the_old_one() {
        let parent = window(WS_POPUP, None);
        let (made, _end) = busy_page(parent, Duration::from_millis(200));
        assert!(pump(|| made.try_recv().is_ok()).is_some());
        let heard: Rc<Cell<u32>> = Rc::default();
        let (first, second) = (heard.clone(), heard.clone());
        take(
            parent,
            Box::new(|| true),
            Box::new(move |_| first.set(first.get() + 1)),
        );
        take(
            parent,
            Box::new(|| true),
            Box::new(move |_| second.set(second.get() + 10)),
        );
        assert!(pump(|| heard.get() > 0).is_some());
        assert_eq!(heard.get(), 10, "only the newer one is told");

        let asked: Rc<Cell<u32>> = Rc::default();
        let (closed, never) = (asked.clone(), heard.clone());
        take(
            parent,
            Box::new(move || {
                closed.set(closed.get() + 1);
                false
            }),
            Box::new(move |_| never.set(99)),
        );
        assert!(pump(|| asked.get() > 0).is_some());
        assert_eq!(
            heard.get(),
            10,
            "a panel that closed meanwhile takes nothing"
        );
        close(parent);
    }
}
