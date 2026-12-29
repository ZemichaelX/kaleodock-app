//! Tells when what is behind a place on the screen may have changed: the
//! Island sits over other programs' windows and takes its tone from them.
//!
//! One thread, only while someone watches, asleep until Windows says
//! something changed: another window in front, one minimised or restored,
//! a virtual desktop switched (cloaked), the desktop lifted over all windows
//! or put back (Win+D), or one of two windows moved, sized, hidden or
//! closed: the topmost app window over the place, and the one in front,
//! which can be snapped or dragged there. Nothing polls: a change is told
//! at once, and once more when the windows have settled.
//!
//! A dialog, a tool window or a video in a small window of its own counts
//! too for whoever asks [`solid`] (KD-496), and those come and go without
//! ever being in front. So three more things are heard:
//!
//! - One that is shown: [`came`], from the hook the list of apps has on that
//!   event already. Only one that stands behind a watched place gets here.
//! - The end of a move or a sizing by hand, of any window.
//! - Moves of the windows that could be the topmost one there next: those
//!   that lie over the one that is it now, [`OVER`] at most. One that lies
//!   under it changes nothing.
//!
//! Kaleo's own Settings and license window are heard as any app's window
//! (KD-516): opened, moved, minimised or closed. Nothing its other surfaces
//! do is ([`is_news`]).
//!
//! So the busy "a window moved" event is never heard from every program. What
//! that leaves out: a window that lies deeper than that, not in front, which
//! its own program moves to the place without a hand on it.
//!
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
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, GUI_INMOVESIZE, GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo,
    GetMessageW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, KillTimer, MSG,
    OBJID_WINDOW, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT,
    WM_APP, WM_QUIT, WM_TIMER,
};

use super::apps;
use super::cover;
use super::desktop_layer::windows_over_desktop;
use super::monitor::from_win;
use super::peek_scene::frame_bounds;
use super::popup;
use super::shell_order::{ShellOrder, is_new_order};
use crate::appbar::Rect;
use crate::glass::stands::{
    self, Asked, Layer, News, Whose, behind, is_news, lets_through, stands,
};

/// Windows' own maximise and restore animations end within this.
const SETTLE_MS: u32 = 500;
/// Posted to the thread when the place moved: which window is under it is
/// looked up again.
const LOOK: u32 = WM_APP + 0x44;
/// Posted to the thread when a window has come to stand behind the place.
const CAME: u32 = WM_APP + 0x45;
/// How many windows that lie over the one behind the place are followed.
/// On a desk at work there are none or one: a video, a pinned note.
const OVER: usize = 4;

/// The threads of the watches that run, and their places.
static WATCHED: Mutex<Vec<(u32, Arc<Mutex<Rect>>)>> = Mutex::new(Vec::new());

/// Hears that what is behind the place may have changed, on the watch's
/// own thread.
pub type Changed = Box<dyn Fn() + Send>;

struct State {
    place: Arc<Mutex<Rect>>,
    changed: Changed,
    /// The windows whose moves are heard ([`look`]), and the hooks on their
    /// threads.
    followed: Vec<HWND>,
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
        watched().push((thread, Arc::clone(&place)));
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
        watched().retain(|(thread, _)| *thread != self.thread);
        self.post(WM_QUIT);
    }
}

fn watched() -> std::sync::MutexGuard<'static, Vec<(u32, Arc<Mutex<Rect>>)>> {
    WATCHED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A window of another program was shown, or the veil went from one of
/// Kaleo's own ([`popup::round`]). The first comes from the hook the list of
/// apps has on that event, so a watch costs none of its own for it. Said on
/// to the watches whose place it stands behind.
pub(super) fn came(hwnd: HWND) {
    let watched = watched();
    if watched.is_empty() {
        return;
    }
    // Asked without a place first: parts of windows are shown all the time,
    // and are done with at the first question.
    let Some(frame) = stands(&Shown(hwnd), None) else {
        return;
    };
    for (thread, place) in watched.iter() {
        let place = *place.lock().unwrap_or_else(PoisonError::into_inner);
        if meets(frame, place) {
            // SAFETY: plain values; an id of a thread that ended just fails.
            let _ = unsafe { PostThreadMessageW(*thread, CAME, WPARAM(0), LPARAM(0)) };
        }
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
        followed: Vec::new(),
        hooks: Vec::new(),
        order: ShellOrder::hear(EVENT_OBJECT_REORDER, Some(on_event)),
        settling: false,
    }));
    let everywhere: Vec<_> = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, 0),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, 0),
        (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND, 0),
        // Another program's comes by way of `came`.
        (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, std::process::id()),
    ]
    .into_iter()
    .filter_map(|(min, max, process)| hook(min, max, process, 0))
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
            CAME => with(stirred),
            // SAFETY: `msg` came from GetMessageW. This is what delivers the
            // window events.
            _ => drop(unsafe { DispatchMessageW(&raw const msg) }),
        }
    }
    with(|state| follow(state, Vec::new()));
    unhook(everywhere);
    STATE.set(None);
}

/// Hears events of one `process` or one `thread`; 0 is every one, Kaleo's
/// own too: which of its windows count is for [`is_news`] to say.
fn hook(min: u32, max: u32, process: u32, thread: u32) -> Option<HWINEVENTHOOK> {
    let flags = WINEVENT_OUTOFCONTEXT;
    // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
    // out-of-context hooks need no DLL and call back on this thread.
    let hook = unsafe { SetWinEventHook(min, max, None, Some(on_event), process, thread, flags) };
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
        let news = match event {
            EVENT_OBJECT_SHOW => News::Shown,
            EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE | EVENT_OBJECT_LOCATIONCHANGE => News::Moved,
            _ => News::Changed,
        };
        if is_news(news, state.followed.contains(&hwnd), || Shown(hwnd).whose()) {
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

/// The topmost window of any kind that can be seen behind `place`, and its
/// frame (KD-496): an app's, a dialog, a tool window, a video in a small
/// window of its own. `None` over the bare desktop. For what lies over it
/// and takes its look from there; which app is there is [`under`]'s
/// question. One that can be seen through is named together with what is
/// under it, so the first number is a name and no handle.
#[must_use]
pub fn solid(place: Rect) -> Option<(isize, Rect)> {
    let windows = windows_over_desktop().into_iter();
    behind(windows.map(|hwnd| (hwnd.0 as isize, Shown(hwnd))), place)
}

/// The frames of all the windows [`solid`] could name at `place`, whichever
/// lies over the others: next to the topmost one another may show.
#[must_use]
pub fn all_solid(place: Rect) -> Vec<Rect> {
    stands::all_behind(windows_over_desktop().into_iter().map(Shown), place)
}

/// Whether the window `named` by [`solid`] is in full size. `false` for a
/// name that is no handle.
#[must_use]
pub fn in_full_size(named: isize) -> bool {
    cover::is_maximised(HWND(named as *mut core::ffi::c_void))
}

/// A window, for the rule to ask ([`stands`]).
struct Shown(HWND);

impl Asked for Shown {
    fn shown(&self) -> bool {
        // Settings waits on the screen, clipped to nothing, until its page
        // has drawn. Taken for a window then, it would be read as clear and
        // the dock would not read it again.
        apps::is_open(self.0) && !(apps::is_work_window(self.0) && popup::is_veiled(self.0))
    }

    fn frame(&self) -> Option<Rect> {
        frame_bounds(self.0)
    }

    fn click_through(&self) -> bool {
        cover::is_click_through(self.0)
    }

    fn layer(&self) -> Layer {
        if apps::wholly_clear(self.0) {
            Layer::Clear
        } else if apps::blends_by_pixel(self.0) || cover::is_drawn_by_the_card(self.0) {
            Layer::PerPixel
        } else {
            Layer::Solid
        }
    }

    fn is_an_apps(&self) -> bool {
        apps::is_open_app_window(self.0) || apps::is_work_window(self.0)
    }

    fn fills_a_screen(&self) -> bool {
        cover::covers_its_screen(self.0)
    }

    fn is_the_shells(&self) -> bool {
        apps::is_the_shells(&self.class())
    }

    fn class(&self) -> String {
        apps::class_name(self.0)
    }

    fn cloaked(&self) -> bool {
        apps::is_cloaked(self.0)
    }

    fn whose(&self) -> Whose {
        // By name: they are made as the dock's own surfaces are, out of the
        // taskbar, so their style says nothing (KD-516).
        if apps::is_work_window(self.0) {
            Whose::OursOpen
        } else if apps::window_pid(self.0) == std::process::id() {
            Whose::Ours
        } else {
            Whose::Another
        }
    }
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

/// Follows the app window that is under the place now, the topmost window of
/// any kind there and those over it, and the one in front: that can be
/// snapped or dragged there (KD-470).
fn look(state: &mut State) {
    let place = *state.place.lock().unwrap_or_else(PoisonError::into_inner);
    let under = under(place).map(|(handle, _)| HWND(handle as *mut core::ffi::c_void));
    // SAFETY: takes no arguments.
    let front = unsafe { GetForegroundWindow() };
    // The dock or a menu of Kaleo's can be in front, and moves on its own.
    let front = (!front.is_invalid() && Shown(front).whose() != Whose::Ours).then_some(front);
    let mut followed: Vec<HWND> = under.into_iter().chain(front).collect();
    let mut over = 0;
    for hwnd in windows_over_desktop() {
        let Some(frame) = stands(&Shown(hwnd), None) else {
            continue;
        };
        let there = meets(frame, place);
        if there || over < OVER {
            followed.push(hwnd);
        }
        if !there {
            over += 1;
        } else if !lets_through(&Shown(hwnd)) {
            break;
        }
    }
    followed.sort_unstable_by_key(|hwnd| hwnd.0 as isize);
    followed.dedup();
    follow(state, followed);
}

/// Whether `frame` and `place` share any of the screen.
fn meets(frame: Rect, place: Rect) -> bool {
    frame.left < place.right
        && place.left < frame.right
        && frame.top < place.bottom
        && place.top < frame.bottom
}

/// Hears the moves of `targets` instead of the windows followed so far.
fn follow(state: &mut State, targets: Vec<HWND>) {
    if state.followed == targets {
        return;
    }
    unhook(std::mem::take(&mut state.hooks));
    let mut threads: Vec<u32> = targets
        .iter()
        // SAFETY: plain query on a window handle; a stale one reads 0.
        .map(|hwnd| unsafe { GetWindowThreadProcessId(*hwnd, None) })
        // 0 would hear every program.
        .filter(|thread| *thread != 0)
        .collect();
    state.followed = targets;
    threads.sort_unstable();
    threads.dedup();
    for thread in threads {
        let hooks = [
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
        ]
        .map(|(min, max)| hook(min, max, 0, thread));
        state.hooks.extend(hooks.into_iter().flatten());
    }
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "tests")]
mod tests {
    use std::time::Instant;

    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
        SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, WNDCLASSW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };
    use windows::core::w;

    use super::*;

    const PLACE: Rect = Rect {
        left: 300,
        top: 300,
        right: 500,
        bottom: 360,
    };

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: Windows passes our arguments through unchanged.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// A hidden window over all of [`PLACE`], made as every window of ours.
    fn ours() -> HWND {
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("KaleoBehindTest"),
            ..Default::default()
        };
        // SAFETY: a valid class; the second registration just fails.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: plain values; the class is registered.
        unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                w!("KaleoBehindTest"),
                w!(""),
                WS_POPUP,
                PLACE.left - 20,
                PLACE.top - 20,
                PLACE.width() + 40,
                PLACE.height() + 40,
                None,
                None,
                None,
                None,
            )
        }
        .expect("a window")
    }

    fn there(hwnd: HWND) -> bool {
        stands(&Shown(hwnd), Some(PLACE)).is_some()
    }

    fn close(hwnd: HWND) {
        // SAFETY: our own window, on its own thread.
        unsafe { DestroyWindow(hwnd) }.expect("closed");
    }

    /// Settings is made as the dock is, and was taken for a part of it
    /// (KD-516).
    #[test]
    fn a_work_window_stands_behind_a_glass_and_another_surface_does_not() {
        let (settings, dock) = (ours(), ours());
        apps::add_work_window(settings);
        assert!(!there(settings), "hidden");
        for hwnd in [settings, dock] {
            // SAFETY: our own window.
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
        assert!(there(settings));
        assert!(!there(dock));
        popup::veil(settings);
        assert!(popup::is_veiled(settings) && !popup::is_veiled(dock));
        assert!(!there(settings), "its page has not drawn yet");
        apps::drop_work_window(settings);
        close(settings);
        close(dock);
    }

    /// Until `told` is quiet for longer than a watch takes to settle. Other
    /// programs' windows can come and go meanwhile.
    fn until_quiet(told: &mpsc::Receiver<()>) {
        let from = Instant::now();
        while told.recv_timeout(Duration::from_millis(900)).is_ok()
            && from.elapsed() < Duration::from_secs(5)
        {}
    }

    /// The first opening on a slow PC: the watch has long settled on the
    /// bare desktop when the page has drawn, and Windows may keep the
    /// keyboard elsewhere, so no window comes to the front either.
    #[test]
    fn a_veil_that_goes_late_is_told() {
        let settings = ours();
        apps::add_work_window(settings);
        let (tell, told) = mpsc::channel();
        let changed = move || {
            let _ = tell.send(());
        };
        let watch = BehindWatch::start(PLACE, Box::new(changed)).expect("a watch");
        popup::veil(settings);
        // SAFETY: our own window.
        let _ = unsafe { ShowWindow(settings, SW_SHOWNOACTIVATE) };
        std::thread::sleep(Duration::from_millis(1500));
        until_quiet(&told);
        assert!(!there(settings), "veiled");
        popup::round(settings, PLACE.width() + 40, PLACE.height() + 40, 12);
        assert!(there(settings));
        assert!(
            told.recv_timeout(Duration::from_millis(800)).is_ok(),
            "the veil went and nobody was told"
        );
        drop(watch);
        apps::drop_work_window(settings);
        close(settings);
    }

    /// Opened, moved by its own title bar, minimised (Kaleo hides it) and
    /// opened again: each is told.
    #[test]
    fn what_a_work_window_does_is_told() {
        let settings = ours();
        apps::add_work_window(settings);
        let (tell, told) = mpsc::channel();
        let watch = BehindWatch::start(
            PLACE,
            Box::new(move || {
                let _ = tell.send(());
            }),
        )
        .expect("a watch");
        let show = |how| {
            // SAFETY: our own window.
            let _ = unsafe { ShowWindow(settings, how) };
        };
        let to = |top| {
            let how = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
            // SAFETY: our own window.
            unsafe { SetWindowPos(settings, None, PLACE.left - 20, top, 0, 0, how) }
                .expect("moved");
        };
        let steps: [(&str, &dyn Fn()); 5] = [
            ("opened", &|| show(SW_SHOWNOACTIVATE)),
            ("moved away", &|| to(PLACE.bottom + 100)),
            ("moved back", &|| to(PLACE.top - 20)),
            ("minimised", &|| show(SW_HIDE)),
            ("opened again", &|| show(SW_SHOWNOACTIVATE)),
        ];
        for (what, step) in steps {
            // It follows what is there now, then.
            until_quiet(&told);
            let from = Instant::now();
            step();
            assert!(
                told.recv_timeout(Duration::from_millis(800)).is_ok(),
                "{what}: not told after {:?}",
                from.elapsed()
            );
        }
        drop(watch);
        apps::drop_work_window(settings);
        close(settings);
    }
}
