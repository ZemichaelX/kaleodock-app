//! Watches for a window over the whole of an area of the screen: a
//! maximised or full-screen app over the desktop widgets.
//!
//! One thread, only while someone watches, asleep until Windows says
//! something changed: another window in front, one minimised or restored,
//! a virtual desktop switched (cloaked), or the window that matters now
//! moved, sized, hidden or closed. That one is the window over the area,
//! or the one in front while there is none, so the busy "a window moved"
//! event is only heard from one program. Nothing polls: after a change it
//! looks once more when the windows have had time to settle.

use std::cell::RefCell;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};

use tracing::{debug, warn};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::SHQueryUserNotificationState;
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DispatchMessageW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GWL_EXSTYLE, GWL_STYLE,
    GetForegroundWindow, GetLayeredWindowAttributes, GetMessageW, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowThreadProcessId, IsZoomed, KillTimer,
    LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, LWA_COLORKEY, MSG, OBJID_WINDOW, PM_NOREMOVE,
    PeekMessageW, PostThreadMessageW, SM_CMONITORS, SetTimer, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_QUIT, WM_TIMER, WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use super::apps;
use super::desktop_layer;
use super::monitor;
use super::peek_scene::{frame_bounds, window_rect};
use crate::appbar::Rect;
use crate::cover::{
    Cover, Filler, Front, Guard, Looks, Seen, ShellState, app_has_screen, app_is_under_the_desktop,
    clear_window, guards_under_overlay, had_a_screen, hides, ordinary_filler, ordinary_maximised,
    seen_through, shell_says_fullscreen, shell_word_counts,
};

/// Windows' own maximise and restore animations end within this.
const SETTLE_MS: u32 = 500;
/// Posted to the thread to look again.
const LOOK: u32 = WM_APP + 0x43;

/// Hears whether the area is covered, on the watch's own thread.
pub type Changed = Box<dyn Fn(bool) + Send>;

struct State {
    area: Arc<Mutex<Rect>>,
    changed: Changed,
    cover: Cover,
    /// The window whose moves are heard, and the hooks on its thread.
    followed: Option<HWND>,
    hooks: Vec<HWINEVENTHOOK>,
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
pub struct CoverWatch {
    thread: u32,
    area: Arc<Mutex<Rect>>,
}

impl CoverWatch {
    /// Watches `area` (physical pixels). `changed` hears each change, and
    /// nothing at first unless the area is covered already. `None` when
    /// there is no thread for it: then nothing ever counts as covered.
    pub fn start(area: Rect, changed: Changed) -> Option<Self> {
        let area = Arc::new(Mutex::new(area));
        let shared = Arc::clone(&area);
        let (ready, started) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("cover".into())
            .spawn(move || run(shared, changed, &ready));
        if let Err(err) = thread {
            warn!(%err, "cover: no thread, covered widgets go on");
            return None;
        }
        let thread = started.recv().ok()?;
        Some(Self { thread, area })
    }

    /// The area moved or changed size.
    pub fn set_area(&self, area: Rect) {
        *self.area.lock().unwrap_or_else(PoisonError::into_inner) = area;
        self.look();
    }

    /// Looks again, for a change Windows tells someone else about.
    pub fn look(&self) {
        self.post(LOOK);
    }

    fn post(&self, message: u32) {
        // SAFETY: plain values; an id of a thread that ended just fails.
        let _ = unsafe { PostThreadMessageW(self.thread, message, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for CoverWatch {
    fn drop(&mut self) {
        self.post(WM_QUIT);
    }
}

fn run(area: Arc<Mutex<Rect>>, changed: Changed, ready: &mpsc::Sender<u32>) {
    let mut msg = MSG::default();
    // SAFETY: gives this thread its message queue, so nothing posted from
    // here on is lost; `msg` is a valid out-pointer.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE) };
    STATE.set(Some(State {
        area,
        changed,
        cover: Cover::default(),
        followed: None,
        hooks: Vec::new(),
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
    with(|state| look(state, true));
    // SAFETY: a standard message loop on this thread.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        match msg.message {
            WM_TIMER if msg.hwnd.is_invalid() => {
                // SAFETY: the thread timer that just fired, ours.
                let _ = unsafe { KillTimer(None, msg.wParam.0) };
                with(|state| {
                    state.settling = false;
                    look(state, true);
                });
            }
            LOOK => with(stirred),
            // SAFETY: `msg` came from GetMessageW. This is what delivers the
            // window events.
            _ => drop(unsafe { DispatchMessageW(&raw const msg) }),
        }
    }
    with(|state| {
        follow(state, None);
    });
    unhook(everywhere);
    STATE.set(None);
}

fn hook(min: u32, max: u32, thread: u32) -> Option<HWINEVENTHOOK> {
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
    // out-of-context hooks need no DLL and call back on this thread.
    let hook = unsafe { SetWinEventHook(min, max, None, Some(on_event), 0, thread, flags) };
    if hook.is_invalid() {
        debug!(min, max, "cover: a window event hook failed");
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
    // The caret and the pointer move too, and so do buttons in a window.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed() {
        return;
    }
    with(|state| {
        let one_window = (EVENT_OBJECT_DESTROY..=EVENT_OBJECT_HIDE).contains(&event)
            || event == EVENT_OBJECT_LOCATIONCHANGE;
        if !one_window || state.followed == Some(hwnd) {
            stirred(state);
        }
    });
}

/// Something changed: covered, it looks now, so the widgets are back with
/// the desktop; either way it looks once the windows have settled.
fn stirred(state: &mut State) {
    if state.cover.covered() {
        look(state, false);
    }
    settle(state);
}

/// Looks once more when the windows have settled.
fn settle(state: &mut State) {
    if !state.settling {
        // SAFETY: a thread timer (no window, no callback), stopped when it
        // fires.
        state.settling = unsafe { SetTimer(None, 0, SETTLE_MS, None) } != 0;
    }
}

fn look(state: &mut State, settled: bool) {
    let area = *state.area.lock().unwrap_or_else(PoisonError::into_inner);
    // With the desktop lifted over the windows (Win+D) the widgets are on it,
    // and what is under it hides none of them (KD-447).
    let over = desktop_layer::windows_over_desktop()
        .into_iter()
        .find(|hwnd| covers(*hwnd, area));
    // SAFETY: takes no arguments.
    let front = unsafe { GetForegroundWindow() };
    let was = state.followed;
    let heard = follow(state, over.or((!front.is_invalid()).then_some(front)));
    // A window whose moves can't be heard covers nothing: the widgets would
    // stay away after it made room.
    if let Some(covered) = state.cover.look(over.is_some() && heard, settled) {
        debug!(covered, "cover: changed");
        (state.changed)(covered);
    }
    // It may have moved between the look and the hook.
    if state.followed != was {
        settle(state);
    }
}

/// Hears the moves of `target` instead of the window followed so far.
/// Returns whether it can.
fn follow(state: &mut State, target: Option<HWND>) -> bool {
    if state.followed == target {
        return !state.hooks.is_empty();
    }
    unhook(std::mem::take(&mut state.hooks));
    state.followed = target;
    let Some(hwnd) = target else {
        return false;
    };
    // SAFETY: plain query on a window handle; a stale one reads 0.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
    // 0 would hear every program.
    if thread == 0 {
        return false;
    }
    let hooks = [
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
    ]
    .map(|(min, max)| hook(min, max, thread));
    let both = hooks.iter().all(Option::is_some);
    state.hooks.extend(hooks.into_iter().flatten());
    if !both {
        unhook(std::mem::take(&mut state.hooks));
    }
    both
}

/// Whether `hwnd` is an app's window that hides all of `area`. Only what
/// the taskbar would show counts, which leaves out cloaked windows (another
/// virtual desktop's), and nothing that may be seen through. When unsure it
/// doesn't: widgets that stop in plain sight are worse than some drawing
/// nobody sees.
fn covers(hwnd: HWND, area: Rect) -> bool {
    frame_bounds(hwnd).is_some_and(|frame| hides(frame, area)) && is_solid(hwnd)
}

/// Whether nothing behind `hwnd` can be seen through it.
fn is_solid(hwnd: HWND) -> bool {
    apps::is_open_app_window(hwnd)
        && !seen_through(&looks(hwnd))
        && (!is_topmost(hwnd) || game_has_the_screen())
}

/// The frames of the windows on screen that hide what is behind them, in
/// physical pixels: which widgets F6 passes over.
#[must_use]
pub fn solid_frames() -> Vec<Rect> {
    desktop_layer::windows_over_desktop()
        .into_iter()
        .filter(|hwnd| is_solid(*hwnd))
        .filter_map(frame_bounds)
        .collect()
}

/// How Windows blends `hwnd` with what is under it.
fn looks(hwnd: HWND) -> Looks {
    let ex = ex_style(hwnd);
    let mut key = COLORREF::default();
    let mut alpha = 0u8;
    let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS::default();
    let layered = ex & WS_EX_LAYERED.0 != 0;
    // SAFETY: valid out-pointers for the call. It fails for a window drawn
    // with an alpha of its own per pixel.
    let read = layered
        && unsafe {
            GetLayeredWindowAttributes(
                hwnd,
                Some(&raw mut key),
                Some(&raw mut alpha),
                Some(&raw mut flags),
            )
        }
        .is_ok();
    Looks {
        // Tool windows are overlays and panels, also those that ask for a
        // taskbar button. Without a surface of its own (a see-through
        // Terminal), Windows can't say whether a window is opaque.
        overlay: ex & (WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOREDIRECTIONBITMAP.0) != 0,
        layered,
        alpha: (read && !flags.contains(LWA_COLORKEY)).then(|| {
            if flags.contains(LWA_ALPHA) {
                alpha
            } else {
                u8::MAX
            }
        }),
    }
}

pub(crate) fn is_topmost(hwnd: HWND) -> bool {
    ex_style(hwnd) & WS_EX_TOPMOST.0 != 0
}

fn ex_style(hwnd: HWND) -> u32 {
    // SAFETY: plain query on a window handle; a stale handle reads 0.
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    // Extended styles live in the low 32 bits.
    u32::try_from(ex & 0xFFFF_FFFF).unwrap_or(0)
}

/// The answer a test build gives in place of Windows'
/// ([`ShellState::code`]; 0: none, Windows answers).
static ANSWER_AS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// For a test build only (`shell=<name>`): every later question gets
/// `state` as Windows' answer, or Windows' own again with `None`.
pub fn answer_as(state: Option<ShellState>) {
    ANSWER_AS.store(
        state.map_or(0, ShellState::code),
        std::sync::atomic::Ordering::SeqCst,
    );
}

/// Windows' own word on what the user is doing, for the whole PC. Every
/// question to `SHQueryUserNotificationState` in the app goes through here.
#[must_use]
pub fn shell_answer() -> ShellState {
    if let Some(state) = ShellState::from_code(ANSWER_AS.load(std::sync::atomic::Ordering::SeqCst))
    {
        return state;
    }
    // SAFETY: takes no arguments but its own out-value.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => ShellState::from_value(state.0),
        Err(_) => ShellState::NoAnswer,
    }
}

/// Windows' own word, as the dock takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShellWord {
    /// Windows counts a full-screen app (or a game, or a presentation) in
    /// front now, and its word counts ([`shell_says_fullscreen`]).
    fullscreen: bool,
    /// No app has the screen by that word, and one may take it with no
    /// notice: the dock guards.
    guard: Guard,
}

/// Windows' word and whether the dock guards: one look at the windows
/// that fill a screen for both.
///
/// Whatever Windows says, no app has the screen while the one that had it
/// is under the shown desktop (KD-463).
fn shell_word() -> ShellWord {
    let state = shell_answer();
    if fullscreen_app_is_under_the_desktop() {
        return ShellWord {
            fullscreen: false,
            guard: Guard::UnderDesktop,
        };
    }
    let fillers = fillers();
    let fullscreen = says_fullscreen(state, &fillers);
    let guard = if guards_under_overlay(fullscreen, &fillers) {
        Guard::Overlay
    } else {
        Guard::No
    };
    ShellWord { fullscreen, guard }
}

/// Whether Windows itself counts a full-screen app (or a game, or a
/// presentation) in front now. Checked when the shell says a full-screen
/// app opened: that notice also comes, with no app filling the screen,
/// when Windows brings its own hidden taskbar forward.
///
/// "Busy" alone counts only for a solid window that fills a screen and
/// isn't an ordinary maximised one ([`shell_says_fullscreen`]).
#[must_use]
pub fn shell_sees_fullscreen() -> bool {
    let state = shell_answer();
    if state.fullscreen() && fullscreen_app_is_under_the_desktop() {
        false
    } else if state == ShellState::Busy {
        says_fullscreen(state, &fillers())
    } else {
        state.fullscreen()
    }
}

/// The fault put back, for a test build (`on-top-once`): "busy" counts
/// whatever is on the screen, as it did for a clear window that takes
/// clicks, a maximised one and the bare desktop before KD-405.
static BUSY_ALWAYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// For a test build only: see [`BUSY_ALWAYS`].
pub fn busy_always(counts: bool) {
    BUSY_ALWAYS.store(counts, std::sync::atomic::Ordering::SeqCst);
}

fn says_fullscreen(state: ShellState, fillers: &[Filler]) -> bool {
    if state != ShellState::Busy {
        return state.fullscreen();
    }
    BUSY_ALWAYS.load(std::sync::atomic::Ordering::SeqCst)
        || shell_says_fullscreen(state, fillers, front(), screens())
}

/// What is in front now, for the rule on "busy".
fn front() -> Front {
    // SAFETY: takes no arguments.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return Front::Other;
    }
    if apps::is_desktop(hwnd) {
        return Front::Desktop;
    }
    let app = apps::window_pid(hwnd);
    let ordinary = app != std::process::id()
        && apps::is_on_screen(hwnd)
        && !apps::is_shell_pane_window(hwnd)
        && !is_topmost(hwnd)
        && !is_clear(hwnd);
    let on = monitor::bounds_for(hwnd);
    monitor::all()
        .iter()
        .position(|screen| Some(*screen) == on)
        .filter(|_| ordinary)
        .map_or(Front::Other, |screen| Front::Window { screen, app })
}

/// Whether `hwnd` is clear, or a tool window ([`clear_window`]).
fn is_clear(hwnd: HWND) -> bool {
    clear_window(ex_style(hwnd), looks(hwnd).alpha)
}

/// The windows that fill a screen now, for the log: what each is by its
/// styles and its place, never its title or its app. Windows' "busy" is
/// about one of them, and which kind it was is what no log said (KD-405).
#[must_use]
pub fn fillers_for_the_log() -> String {
    let said: Vec<String> = filling()
        .into_iter()
        .map(|(hwnd, screen)| {
            let filler = filler(hwnd, screen);
            let facts = [
                (is_maximised(hwnd), " maximised"),
                (ends_at_the_edges(hwnd), " to the edges"),
                (apps::is_store_frame(hwnd), " store"),
                (is_topmost(hwnd), " topmost"),
                (filler.clear, " clear"),
                (filler.ordinary_maximised, " ordinary"),
            ];
            let facts: String = facts
                .iter()
                .filter(|fact| fact.0)
                .map(|fact| fact.1)
                .collect();
            format!(
                "style {:#010x} ex {:#010x}{facts}",
                style(hwnd),
                ex_style(hwnd)
            )
        })
        .collect();
    let front = match front() {
        Front::Desktop => "the desktop",
        Front::Window { .. } => "an ordinary window",
        Front::Other => "something else",
    };
    let said = if said.is_empty() {
        "none".to_owned()
    } else {
        said.join("; ")
    };
    format!("{said}; in front: {front}")
}

fn fillers() -> Vec<Filler> {
    filling()
        .into_iter()
        .map(|(hwnd, screen)| filler(hwnd, screen))
        .collect()
}

/// Every window of another program that fills a whole screen now, tool
/// windows too: overlays are tool windows more often than not. Windows'
/// own panes and the dock's windows never count. Top of the z-order first,
/// each with the place of its screen in the list of screens.
fn filling() -> Vec<(HWND, usize)> {
    // SAFETY: takes no arguments.
    let own = unsafe { GetCurrentProcessId() };
    let screens = monitor::all();
    apps::shown_windows(own)
        .into_iter()
        .filter(|hwnd| !apps::is_shell_pane_window(*hwnd))
        .filter_map(|hwnd| {
            let frame = frame_bounds(hwnd)?;
            let screen = screens.iter().position(|screen| hides(frame, *screen))?;
            Some((hwnd, screen))
        })
        .collect()
}

/// `hwnd`, which fills the screen at `screen` in the list, as the rule for
/// Windows' "busy" sees it.
fn filler(hwnd: HWND, screen: usize) -> Filler {
    Filler {
        screen,
        app: apps::window_pid(hwnd),
        clear: is_clear(hwnd),
        ordinary_maximised: ordinary_filler(
            is_maximised(hwnd),
            style(hwnd),
            apps::is_store_frame(hwnd),
            ends_at_the_edges(hwnd),
        ),
    }
}

/// Whether `hwnd`'s box is exactly its screen's: no resize border hangs
/// over the edges, as a maximised window's does.
fn ends_at_the_edges(hwnd: HWND) -> bool {
    window_rect(hwnd).is_some_and(|window| monitor::bounds_for(hwnd) == Some(window))
}

/// Whether the dock has stepped back for a full-screen app.
pub(crate) fn dock_is_back() -> bool {
    DOCK_STEPPED_BACK.load(std::sync::atomic::Ordering::SeqCst)
}

/// Whether the pointer goes through `hwnd`.
pub(crate) fn is_click_through(hwnd: HWND) -> bool {
    ex_style(hwnd) & WS_EX_TRANSPARENT.0 != 0
}

/// Whether only the graphics card has what `hwnd` draws, so nobody else can
/// say where it is clear. New overlays are that, and new apps too.
pub(crate) fn is_drawn_by_the_card(hwnd: HWND) -> bool {
    ex_style(hwnd) & WS_EX_NOREDIRECTIONBITMAP.0 != 0
}

/// Whether `hwnd` covers the whole of the screen it is on.
pub(crate) fn covers_its_screen(hwnd: HWND) -> bool {
    frame_bounds(hwnd)
        .is_some_and(|frame| monitor::bounds_for(hwnd).is_some_and(|screen| hides(frame, screen)))
}

/// Whether `hwnd` is a clear window over the whole of the screen it is on:
/// an overlay. Asked as such a window is shown, so a dock that started
/// before the overlay asks again (KD-346). One read of its styles for any
/// other window.
#[must_use]
pub fn is_overlay_over_a_screen(hwnd: HWND) -> bool {
    let maybe = WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0;
    ex_style(hwnd) & maybe != 0 && covers_its_screen(hwnd) && is_clear(hwnd)
}

/// Whether a game draws the whole screen itself. A topmost window over
/// everything is that, or an overlay (a recorder, a screenshot being
/// picked) that may be clear without any style that says so.
#[must_use]
pub fn game_has_the_screen() -> bool {
    shell_answer().game()
}

/// What says an app has the whole of a monitor now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fullscreen {
    /// Windows' own answer ([`shell_sees_fullscreen`]).
    pub shell: bool,
    /// The dock's own look: an app's window, the top one there, fills the
    /// whole monitor ([`app_fills`]).
    pub window: bool,
    /// Whether, and why, the dock guards for an app that takes the screen
    /// with no notice from Windows: one that starts under a clear overlay
    /// (KD-346), or comes back from under the desktop (KD-463).
    pub guard: Guard,
}

impl Fullscreen {
    /// Either says so. Windows alone is not enough: on the CI runner it
    /// said nothing for a borderless window, a browser video, a topmost one
    /// or exclusive Direct3D (KD-211).
    #[must_use]
    pub fn any(self) -> bool {
        self.shell || self.window
    }
}

/// Whether an app has the whole of `monitor` (physical pixels) now.
#[must_use]
pub fn fullscreen_on(monitor: Rect) -> Fullscreen {
    let word = shell_word();
    Fullscreen {
        shell: word_counts(word.fullscreen, Some(monitor)),
        window: app_fills(monitor),
        guard: word.guard,
    }
}

/// Whether an app has the screen by Windows' word alone, before the dock
/// knows which monitor it is on.
#[must_use]
pub fn fullscreen_anywhere() -> Fullscreen {
    let word = shell_word();
    Fullscreen {
        shell: word.fullscreen,
        window: false,
        guard: word.guard,
    }
}

/// Windows' word, for the screen `here` (KD-274,
/// [`shell_word_counts`]): it is for the whole PC, so
/// with several screens it counts unless the dock's own look finds an app
/// filling another screen.
fn shell_counts(here: Option<Rect>) -> bool {
    word_counts(shell_sees_fullscreen(), here)
}

/// [`shell_counts`], with Windows' word already asked (`says`).
fn word_counts(says: bool, here: Option<Rect>) -> bool {
    if !says {
        return false;
    }
    let screens = screens();
    let another_filled = screens > 1
        && monitor::all()
            .into_iter()
            .filter(|screen| Some(*screen) != here)
            .any(app_fills);
    shell_word_counts(true, screens, another_filled)
}

/// How many screens Windows shows the desktop on.
#[must_use]
pub fn screens() -> u32 {
    // SAFETY: a plain read of a system value.
    u32::try_from(unsafe { GetSystemMetrics(SM_CMONITORS) }).unwrap_or(0)
}

/// Whether the dock has stepped back for a full-screen app: the one place
/// that hears Windows' notices and asks again after an Explorer restart, a
/// start and a screen change (KD-215, KD-216).
static DOCK_STEPPED_BACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Told by the dock each time it steps back for a full-screen app or comes
/// back.
pub fn dock_stepped_back(back: bool) {
    DOCK_STEPPED_BACK.store(back, std::sync::atomic::Ordering::SeqCst);
}

/// Whether an app has the whole screen the window in front is on: what a
/// reminder, a card or a Scene asks before it comes up, so none of them
/// comes over a game or a full-screen video. The dock's own state first,
/// then Windows' word, then a look at the window in front, for what comes
/// up before the dock has heard anything.
#[must_use]
pub fn fullscreen_in_front() -> bool {
    if DOCK_STEPPED_BACK.load(std::sync::atomic::Ordering::SeqCst) {
        return true;
    }
    // SAFETY: takes no arguments.
    let front = unsafe { GetForegroundWindow() };
    let here = (!front.is_invalid())
        .then(|| monitor::bounds_for(front))
        .flatten();
    shell_counts(here) || here.is_some_and(app_fills)
}

/// Whether an app's window, the top one there, fills all of `monitor`
/// (see [`app_has_screen`]). Windows' own panes and the dock's windows
/// never count, nor one under the shown desktop: nobody sees it (KD-463).
/// Asks Explorer nothing.
#[must_use]
pub fn app_fills(monitor: Rect) -> bool {
    let (over, _) = seen_apps();
    app_has_screen(over.into_iter().map(|(_, seen)| seen), monitor)
}

/// The windows that had a screen at the last look, by handle
/// ([`had_a_screen`]).
static HAD_A_SCREEN: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// Whether the app that had a screen is under the shown desktop
/// ([`app_is_under_the_desktop`]).
fn fullscreen_app_is_under_the_desktop() -> bool {
    let (over, under) = seen_apps();
    let screens = monitor::all();
    let mut had = HAD_A_SCREEN.lock().unwrap_or_else(PoisonError::into_inner);
    *had = had_a_screen(&had, &over, &under, &screens);
    app_is_under_the_desktop(&over, &under, &screens, &had)
}

/// The windows the full-screen look goes by, by handle, over the desktop and
/// under it, each the top one first.
type ByHandle = Vec<(isize, Seen)>;
fn seen_apps() -> (ByHandle, ByHandle) {
    // SAFETY: takes no arguments.
    let own = unsafe { GetCurrentProcessId() };
    let over_desktop = desktop_layer::windows_over_desktop();
    let (over, under): (Vec<HWND>, Vec<HWND>) = apps::seen_windows(own)
        .into_iter()
        .filter(|hwnd| !apps::is_shell_pane_window(*hwnd))
        .partition(|hwnd| over_desktop.contains(hwnd));
    (
        over.into_iter().filter_map(seen_app).collect(),
        under.into_iter().filter_map(seen_app).collect(),
    )
}

fn seen_app(hwnd: HWND) -> Option<(isize, Seen)> {
    let seen = Seen {
        frame: frame_bounds(hwnd)?,
        topmost: is_topmost(hwnd),
        ordinary_maximised: ordinary_maximised(is_maximised(hwnd), style(hwnd)),
        clear: is_clear(hwnd),
    };
    Some((hwnd.0 as isize, seen))
}

pub(super) fn is_maximised(hwnd: HWND) -> bool {
    // SAFETY: plain query on a window handle; a stale handle reads false.
    unsafe { IsZoomed(hwnd) }.as_bool()
}

fn style(hwnd: HWND) -> u32 {
    // SAFETY: plain query on a window handle; a stale handle reads 0.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    // Styles live in the low 32 bits.
    u32::try_from(style & 0xFFFF_FFFF).unwrap_or(0)
}

/// Windows' own answer, by name, for the log.
#[must_use]
pub fn shell_state() -> &'static str {
    shell_answer().name()
}
