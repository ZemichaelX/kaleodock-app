//! Apps in the dock, on Windows: finds the windows the taskbar would show,
//! keeps the dock's list current, and does what the dock asks (focus,
//! launch, minimise, close, pin).
//!
//! It all runs on one thread of its own that sleeps in its message loop.
//! One record of the windows ([`Tracker`]) is kept current by Windows'
//! events, each applied as it arrives: the shell says when a window is
//! created, destroyed, retitled or flashes; WinEvent hooks say when one is
//! shown, hidden, cloaked, minimised, restored or brought to the front. An
//! event reads only the window it names. The dock hears about a burst of
//! changes once, a frame later, and only about real ones.
//!
//! A click never trusts the record alone: it reads Windows again (the
//! window in front, which windows are minimised) and decides from that,
//! the rules being the taskbar's (`docs/dock-behaviour.md`). Each click is
//! logged with what was in front, the decision and Windows' answer.

mod end_task;
mod jumplist;
mod names;
pub use names::description as program_description;
pub mod shell;
mod windows;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DispatchMessageW, EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER,
    EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    HSHELL_WINDOWACTIVATED, IsIconic, KillTimer, MSG, OBJID_WINDOW, PBT_APMRESUMEAUTOMATIC,
    PostMessageW, RegisterClassW, RegisterShellHookWindow, RegisterWindowMessageW, SC_CLOSE,
    SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SetTimer, ShowWindowAsync, SwitchToThisWindow,
    TranslateMessage, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_POWERBROADCAST,
    WM_SYSCOMMAND, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use ::windows::core::w;
use tracing::{debug, info, warn};

pub use self::jumplist::{JumpGroup, JumpItem, JumpList, JumpOpen};
use self::names::Names;
use self::shell::AppIndex;
use self::windows::ProcessCache;
pub use self::windows::is_minimized;
use crate::apps::{
    Arranger, Comebacks, DockApp, Identity, Launch, OpenWindow, Opened, PinnedApp, Starting,
    start_needs_press,
};
use crate::background::{Background, Waited};
use crate::edit::AppsBefore;
use crate::scenes::{Pins, SavePins, SceneId, ShowPins};
use crate::search::in_parts;
use crate::shortcuts::AppKeys;
pub use crate::tracker::ClickInput;
use crate::tracker::{
    Decision, Front, Probe, Seen, Tracker, came_forward, can_have_it_back, decide, gives_way,
};
use crate::win::shell_order::{ShellOrder, is_new_order};

/// The dock hears about changes this close together once (about a frame).
const PUBLISH_AFTER: Duration = Duration::from_millis(15);
/// How long Start has to close before it is told again.
const START_GOES_WITHIN: Duration = Duration::from_millis(400);
/// How long icons that are read wait for the next ones: where Windows takes
/// long for each, they come as they are ready (KD-550).
const ICONS_EVERY: Duration = Duration::from_millis(60);
const PUBLISH_TIMER: usize = 1;
/// Fires when the app started longest ago stops counting as starting.
const STARTING_TIMER: usize = 2;
/// Reads the keyboard again a moment after a window first asks for
/// attention ([`Tracker::settle_attention`]).
const ATTENTION_TIMER: usize = 3;
const ATTENTION_RECHECK_MS: u32 = 300;
/// Posted to the thread's window when a command is waiting.
const COMMAND: u32 = WM_APP + 0x41;
/// Posted to the thread's window when the full-screen watch turns on or off.
const FULLSCREEN_WATCH: u32 = WM_APP + 0x42;
/// Shell hook codes missing from the bindings (`winuser.h`).
const HSHELL_RUDEAPPACTIVATED: u32 = 0x8004;
const HSHELL_FLASH: u32 = 0x8006;
const HSHELL_WINDOWCREATED: u32 = 1;
const HSHELL_WINDOWDESTROYED: u32 = 2;
const HSHELL_REDRAW: u32 = 6;
const HSHELL_WINDOWREPLACED: u32 = 13;
/// The longest a menu waits for the app's jump list: after that it opens
/// without it.
const JUMP_LIST_BUDGET: Duration = Duration::from_millis(250);

/// The jump list of the app with this ID for its menu, or `None` when
/// Windows hasn't handed it over in 250 ms: the menu then opens without
/// it. Read on a thread of its own, never on the apps thread or the
/// caller's (KD-281; see `jumplist::read_within`). Call it off the UI
/// thread: it waits those 250 ms.
#[must_use]
pub fn jump_list(app_id: &str) -> Option<JumpList> {
    jumplist::read_within(app_id, JUMP_LIST_BUDGET)
}

/// One window of an app, as the dock shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowView {
    pub id: u64,
    pub identity: Identity,
    pub title: String,
    pub minimized: bool,
}

/// One app, as the dock shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Independent states the slot shows at once.
pub struct AppView {
    pub key: String,
    pub name: String,
    pub pinned: bool,
    pub active: bool,
    pub attention: bool,
    /// Started from the dock and no new window of its yet (at most 10 s).
    pub starting: bool,
    /// Its windows are back after it had none; it didn't start.
    pub came_back: bool,
    pub windows: Vec<WindowView>,
}

/// What an app's right-click menu offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppMenu {
    pub key: String,
    /// The Scene it is opened in (`None`: the Desktop): pinning is for that
    /// one, also when another is on by the time of the choice.
    pub place: Option<SceneId>,
    pub name: String,
    pub pinned: bool,
    /// Something to pin: a running app with a known way to start it.
    pub to_pin: Option<PinnedApp>,
    pub windows: usize,
    /// Its ID for Windows' jump lists, where it has one.
    pub app_id: Option<String>,
    /// Pinned items, the app's categories and its tasks. Empty as the apps
    /// thread hands the menu over: Windows reads the list, as slowly as it
    /// likes, so whoever opens the menu asks for it with [`jump_list`].
    pub jump: JumpList,
    /// End task is on in Windows' settings and the app is running.
    pub end_task: bool,
}

/// Receives new app icons: (app key, PNG file).
pub type IconSink = Box<dyn Fn(Vec<(String, Vec<u8>)>) + Send>;

/// What the app shell hears from the service. Called on the service's
/// thread.
pub struct Listener {
    /// The dock's apps changed.
    pub apps: Box<dyn Fn(Vec<AppView>) + Send>,
    /// Icons for apps seen for the first time, as PNG files.
    pub icons: IconSink,
    /// The dock's own apps are listed, and every icon they have was sent.
    /// Said once: the dock comes with them (KD-550).
    pub filled: Box<dyn Fn() + Send>,
    /// The pinned apps changed (pinned, unpinned, or imported): save them.
    pub pins: Box<dyn Fn(SavePins) + Send>,
    /// The user is about to change the pinned apps of a Scene (`None`: the
    /// Desktop), or the order of the dock's: as they were, for Undo.
    pub changing: Box<dyn Fn(Option<SceneId>, AppsBefore) + Send>,
    /// A click on an app was decided: `true` when it shows or hides the
    /// app's window previews (an app with several windows), `false` when
    /// it did something else, which closes any previews, as on the taskbar.
    /// One report per click, after the decision, so the previews never
    /// depend on the order of messages from the dock.
    pub clicked: Box<dyn Fn(String, bool) + Send>,
}

/// What the window menu (Shift+right-click) does to an app's windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Restore,
    Minimize,
    Maximize,
    Close,
}

/// How a drag of an app ended. Places count from the first app after
/// Start; the place is where the app ends up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragEnd {
    /// Dropped on the dock.
    Dropped(usize),
    /// Moved with Alt+Shift+arrow.
    Keyboard(usize),
    /// Esc during the drag: nothing moves.
    Escape,
    /// Released off the dock: nothing moves.
    Outside,
    /// The drag ended some other way (Windows took the pointer): nothing
    /// moves.
    Lost,
}

/// An app to put in the dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PutIn {
    /// One the dock shows: it runs, or is pinned already.
    Shown(String),
    Listed(PinnedApp),
}

/// Something the dock asks for.
#[derive(Debug)]
pub enum Command {
    /// Another Scene is on: its pinned apps, as the settings file has them.
    SetPins(ShowPins),
    /// Icons are needed at this size now (dock size or display scale
    /// changed): every icon is made again.
    SetIconSize(u32),
    /// A click on an app, decided from Windows as it is when it lands.
    Click(String, ClickInput),
    /// Win+1 to Win+0 on the app in that slot (1 to 10, counted from the
    /// first app), as a click on it would.
    Shortcut(u8, AppKeys),
    /// Start another copy, whatever is running.
    Launch(String),
    /// The window menu's choice, for each of the app's windows.
    Windows(String, WindowAction),
    /// Give the keyboard back from the dock to the window that had it.
    ReturnKeyboard,
    FocusWindow(u64),
    CloseWindow(u64),
    /// Close every window of an app.
    CloseApp(String),
    /// Pin an app in the Scene its menu was opened in.
    Pin(Option<SceneId>, PinnedApp),
    /// Take a pin off in the Scene its menu was opened in.
    Unpin(Option<SceneId>, String),
    /// Start search's "Pin to dock" for an app of the Start menu's list
    /// that the dock doesn't show: pinned in the Scene that is on.
    PinListed(PinnedApp),
    /// Start search's "Pin to dock" (`true`) or "Unpin from dock" for an
    /// app the dock shows, by its key, in the Scene that is on.
    PinShown(String, bool),
    /// Edit dock: pinned in the Scene that is on, at this place among the
    /// dock's apps, or behind the last pinned one.
    PutIn(PutIn, Option<usize>),
    /// Edit dock's Undo: the pinned apps and the order they had in that
    /// Scene.
    TakeBack(Option<SceneId>, AppsBefore),
    /// A drag of an app ended: move it, or log why nothing moved.
    Drag(String, DragEnd),
    /// Open an item of an app's jump list, or run one of its tasks.
    OpenJump(JumpOpen),
    /// End the processes of an app's windows (End task).
    EndTask(String),
    Menu(String, Sender<Option<AppMenu>>),
    /// Every window the dock shows, for the window previews.
    Views(Sender<Vec<AppView>>),
    /// The Start button: opens Start, or closes it.
    Start,
    /// Something of ours opens: Windows' Start or search goes, if open.
    CloseStart,
    /// Every window out of the way, or back: Windows' own Win+D.
    ShowDesktop,
}

/// The running service. Cheap to clone; commands are queued and handled on
/// the service's thread in order.
#[derive(Debug, Clone)]
pub struct AppsService {
    hwnd: isize,
    commands: Sender<Command>,
}

impl AppsService {
    /// Starts the service thread. `import_taskbar_pins` copies the Windows
    /// taskbar's pins in first (once, on the first start).
    pub fn start(
        pins: Pins,
        import_taskbar_pins: bool,
        icon_px: u32,
        listener: Listener,
    ) -> std::io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        std::thread::Builder::new()
            .name("apps".into())
            .spawn(move || {
                run(
                    pins,
                    import_taskbar_pins,
                    icon_px,
                    listener,
                    receiver,
                    &ready,
                );
            })?;
        let hwnd = started
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| std::io::Error::other("the apps thread did not start"))?;
        Ok(Self { hwnd, commands })
    }

    pub fn send(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            // SAFETY: posting to the service's window; a stale handle fails.
            let _ =
                unsafe { PostMessageW(Some(HWND(self.hwnd as _)), COMMAND, WPARAM(0), LPARAM(0)) };
        }
    }

    /// Asks the service and waits for the answer, up to `limit`.
    pub fn ask<T>(&self, make: impl FnOnce(Sender<T>) -> Command, limit: Duration) -> Option<T> {
        let (reply, answer) = mpsc::channel();
        self.send(make(reply));
        answer.recv_timeout(limit).ok()
    }
}

struct State {
    hwnd: HWND,
    own_pid: u32,
    shell_hook: u32,
    pins: Pins,
    arranger: Arranger,
    cache: ProcessCache,
    index: AppIndex,
    /// Names for apps the Start menu doesn't list.
    names: Names,
    /// The one record of the windows the dock shows.
    tracker: Tracker,
    /// Each tracked window's process, so a process's cached identity is
    /// forgotten when its last window goes (process ids are reused).
    pids: HashMap<u64, u32>,
    comebacks: Comebacks,
    apps: Vec<DockApp>,
    views: Vec<AppView>,
    /// Apps started from the dock that have no new window yet, by key.
    starting: HashMap<String, Starting>,
    /// The Start menu's window, once seen, and when it last closed.
    start: Option<HWND>,
    start_closed_at: Option<Instant>,
    /// When it was last told to close for something of ours.
    start_sent_away: Option<Instant>,
    icon_px: u32,
    icons_sent: HashSet<String>,
    listener: Listener,
    commands: Receiver<Command>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state(f: impl FnOnce(&mut State)) {
    STATE.with(|cell| {
        if let Ok(mut state) = cell.try_borrow_mut()
            && let Some(state) = state.as_mut()
        {
            let uses = state.tracker.uses();
            f(state);
            if state.tracker.uses() != uses
                && let Ok(mut used) = LAST_USED.lock()
            {
                *used = state.tracker.last_used();
            }
        }
    });
}

/// [`Tracker::last_used`], for the switcher: Alt+Tab doesn't wait for the
/// service's thread, which can be busy with an icon or a hung app.
static LAST_USED: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

/// The windows (see `id`) that have been in front since the dock started,
/// the one used last first: the one in front now, if it is an app's.
#[must_use]
pub fn last_used() -> Vec<u64> {
    let mut used = LAST_USED
        .lock()
        .map(|used| used.clone())
        .unwrap_or_default();
    // Read now: the record may be a moment behind.
    if let Front::Window(front) = front_now(std::process::id()) {
        used.retain(|window| *window != front);
        used.insert(0, front);
    }
    used
}

/// Whether the window stays over all others that aren't always on top too.
#[must_use]
pub fn is_always_on_top(window: isize) -> bool {
    crate::win::cover::is_topmost(HWND(window as _))
}

fn run(
    pins: Pins,
    import_taskbar_pins: bool,
    icon_px: u32,
    listener: Listener,
    commands: Receiver<Command>,
    ready: &Sender<isize>,
) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let Some(hwnd) = create_window() else {
        warn!("apps: could not create the service window; the dock shows no apps");
        (listener.filled)();
        return;
    };
    // SAFETY: registers our hidden window for shell notifications.
    let hooked = unsafe { RegisterShellHookWindow(hwnd) }.as_bool();
    // SAFETY: a static string.
    let shell_hook = unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) };
    install_hooks();
    APPS_WINDOW.store(hwnd.0 as isize, std::sync::atomic::Ordering::SeqCst);
    STATE.set(Some(State {
        hwnd,
        own_pid: std::process::id(),
        shell_hook,
        pins,
        arranger: Arranger::default(),
        cache: ProcessCache::default(),
        index: AppIndex::default(),
        names: Names::default(),
        tracker: Tracker::default(),
        pids: HashMap::new(),
        comebacks: Comebacks::default(),
        apps: Vec::new(),
        views: Vec::new(),
        starting: HashMap::new(),
        start: None,
        start_closed_at: None,
        start_sent_away: None,
        icon_px,
        icons_sent: HashSet::new(),
        listener,
        commands,
    }));
    // The caller waits only for this: everything after runs on our time.
    let _ = ready.send(hwnd.0 as isize);
    with_state(|state| {
        if import_taskbar_pins {
            import_pins(state);
        }
        reconcile(state);
        publish(state);
        super::startup::mark("apps_listed");
        (state.listener.filled)();
        // The rest runs while WebView2 starts. In background mode it gets
        // only CPU and disk time nothing else wants, so it never slows the
        // dock onto the screen. The dock's own few apps and icons above are
        // no such thing: it waits for them, and on a busy PC they took 2.2
        // to 3.5 s in the background (KD-550). Once the page is there and
        // asks, the rest isn't either ([`hurry`]).
        set_background(true);
        hurry();
        // Names and icons from Start for apps that aren't pinned. Built after
        // the first list so the dock fills in at once.
        let started = std::time::Instant::now();
        state.index = AppIndex::build();
        state.names.clear();
        super::startup::mark("apps_named");
        info!(
            ms = started.elapsed().as_millis(),
            shell_hook = hooked,
            "apps: ready"
        );
        state
            .icons_sent
            .retain(|key| state.apps.iter().any(|app| &app.key == key && app.pinned));
        publish(state);
    });
    set_background(false);
    let mut msg = MSG::default();
    // SAFETY: a standard message loop on this thread.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        // SAFETY: `msg` came from GetMessageW.
        let _ = unsafe { TranslateMessage(&raw const msg) };
        // SAFETY: as above.
        unsafe { DispatchMessageW(&raw const msg) };
    }
}

/// Copies the taskbar's pins in after ours (the first start with apps), and
/// saves the result.
fn import_pins(state: &mut State) {
    let found = shell::taskbar_pins();
    info!(
        count = found.len(),
        "apps: copied the Windows taskbar's pins"
    );
    for pin in found {
        if !state
            .pins
            .list
            .iter()
            .any(|known| known.identity.key() == pin.identity.key())
        {
            state.pins.list.push(pin);
        }
    }
    (state.listener.pins)(state.pins.changed());
}

/// The dock's page waits for the apps and their icons (KD-550).
static WAITED: Waited = Waited::new();

thread_local! {
    static QUIET: Background = const { Background::new() };
}

/// The dock's page is there and has asked for the icons: what is left of
/// the first pass is no background work any more. Any thread.
pub fn waited_for() {
    WAITED.wait();
}

/// Between two apps or windows of the first pass. Costs nothing later.
fn hurry() {
    QUIET.with(|quiet| quiet.look(&WAITED, background_mode));
}

/// Into background mode, or out of it, unless [`hurry`] was first.
fn set_background(on: bool) {
    QUIET.with(|quiet| quiet.go(on, background_mode));
}

/// Background mode lowers this thread's CPU, disk and memory priority
/// below every normal thread on the PC, the dock's start-up included.
fn background_mode(on: bool) {
    let mode = if on {
        THREAD_MODE_BACKGROUND_BEGIN
    } else {
        THREAD_MODE_BACKGROUND_END
    };
    // SAFETY: a pseudo-handle for the calling thread; nothing to free.
    let this = unsafe { GetCurrentThread() };
    // SAFETY: changes only the calling thread's own priority.
    if let Err(err) = unsafe { SetThreadPriority(this, mode) } {
        debug!(%err, on, "apps: background mode not changed");
    }
}

fn create_window() -> Option<HWND> {
    // SAFETY: the module handle of this program.
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance.into(),
        lpszClassName: w!("KaleoDockApps"),
        ..Default::default()
    };
    // SAFETY: `class` is valid; registering twice just fails.
    unsafe { RegisterClassW(&raw const class) };
    // SAFETY: a hidden popup of our class. It must be top-level (not
    // message-only) to receive shell hook messages.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("KaleoDockApps"),
            w!("Kaleo Dock apps"),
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
    super::frameless::adopt(hwnd).ok()?;
    Some(hwnd)
}

fn install_hooks() {
    // The foreground hook sees our own windows too: the record must know
    // when the dock has the keyboard (its shortcut, a menu).
    let ranges = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, false),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, true),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, true),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, true),
    ];
    for (min, max, skip_own) in ranges {
        let flags = if skip_own {
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS
        } else {
            WINEVENT_OUTOFCONTEXT
        };
        // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
        // out-of-context hooks need no DLL and call back on this thread.
        let hook = unsafe { SetWinEventHook(min, max, None, Some(on_event), 0, 0, flags) };
        if hook.is_invalid() {
            warn!(min, max, "apps: a window event hook failed");
        }
    }
}

/// Called with a window's handle (as a number) when it closes.
pub type WindowClosed = std::sync::Arc<dyn Fn(isize) + Send + Sync>;

/// Who else wants to know when another program's window closes.
/// Set while the dock has stepped back for a full-screen app, or guards
/// for one (KD-211): a window that goes, hides, gives up the front or
/// changes its size there makes it look again.
static FULLSCREEN_WATCHED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// A look asked for and not yet taken: one at a time, however many windows
/// a closing app takes down with it.
static FULLSCREEN_STIRRED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Has the dock hear [`super::shell_window::ShellEvent::FullscreenStirred`]
/// while a full-screen app has the screen, or while it guards for one
/// (`on`), and not otherwise.
pub fn watch_fullscreen(on: bool) {
    use std::sync::atomic::Ordering::SeqCst;
    if FULLSCREEN_WATCHED.swap(on, SeqCst) != on {
        let window = APPS_WINDOW.load(SeqCst);
        if window != 0 {
            // SAFETY: posting to the apps thread's own window; a stale
            // handle just fails.
            let _ = unsafe {
                PostMessageW(
                    Some(HWND(window as _)),
                    FULLSCREEN_WATCH,
                    WPARAM(0),
                    LPARAM(0),
                )
            };
        }
    }
}

/// The apps thread's window, so a watch turned on elsewhere reaches it.
static APPS_WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

thread_local! {
    /// The hook on the size and place of the windows of the app in front,
    /// with that app's process id: only while the dock watches, and only
    /// for that one app, so a pointer that moves wakes nothing.
    static FRONT_MOVES: std::cell::Cell<Option<(isize, u32)>> = const { std::cell::Cell::new(None) };
    /// Hears the desktop lifted over a full-screen app, and put back
    /// (KD-463): only while the dock watches.
    static DESKTOP_MOVES: RefCell<Option<ShellOrder>> = const { RefCell::new(None) };
}

/// On the apps thread: hears "Show desktop" while the dock watches for a
/// full-screen app. The desktop may be in front already, and then no other
/// window comes to the front.
fn follow_desktop() {
    let on = FULLSCREEN_WATCHED.load(std::sync::atomic::Ordering::SeqCst);
    DESKTOP_MOVES.with_borrow_mut(|order| match order {
        Some(order) if on => order.follow(),
        None if on => {
            *order = Some(ShellOrder::hear(
                EVENT_OBJECT_REORDER,
                Some(on_desktop_moved),
            ));
        }
        _ => *order = None,
    });
}

unsafe extern "system" fn on_desktop_moved(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if is_new_order(event, hwnd) {
        stir_fullscreen(event);
    }
}

/// On the apps thread: hooks the moves of the app in front while the dock
/// watches for a full-screen app, and of no other. A game that fills the
/// screen only after a while says so by growing, which no other event
/// tells (KD-211, round 2B).
fn follow_front() {
    use std::sync::atomic::Ordering::SeqCst;
    let want = if FULLSCREEN_WATCHED.load(SeqCst) {
        // SAFETY: takes no arguments.
        let front = unsafe { GetForegroundWindow() };
        let mut pid = 0u32;
        if !front.is_invalid() {
            // SAFETY: plain query on a window handle; a stale one reads 0.
            unsafe { GetWindowThreadProcessId(front, Some(&raw mut pid)) };
        }
        (pid != 0 && pid != std::process::id()).then_some(pid)
    } else {
        None
    };
    let now = FRONT_MOVES.get();
    if now.map(|(_, pid)| pid) == want {
        return;
    }
    if let Some((hook, _)) = now {
        // SAFETY: a hook this thread set; unhooked once.
        let _ = unsafe { UnhookWinEvent(HWINEVENTHOOK(hook as _)) };
    }
    let hooked = want.and_then(|pid| {
        // SAFETY: `on_front_moved` matches WINEVENTPROC and lives for the
        // program; out of context, it is called back on this thread.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(on_front_moved),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        (!hook.is_invalid()).then_some((hook.0 as isize, pid))
    });
    FRONT_MOVES.set(hooked);
}

unsafe extern "system" fn on_front_moved(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed() || hwnd.is_invalid() {
        return;
    }
    // SAFETY: takes no arguments.
    if hwnd != unsafe { GetForegroundWindow() } {
        return;
    }
    // While the dock is back any move of the window in front can give the
    // screen up. While it only guards, which under an overlay lasts as
    // long as the overlay (KD-346), a move tells it something only when
    // the window now covers its screen: a window dragged about is no
    // reason to look, however many moves it makes.
    if crate::win::cover::dock_is_back() || crate::win::cover::covers_its_screen(hwnd) {
        stir_fullscreen(EVENT_OBJECT_LOCATIONCHANGE);
    }
}

/// The dock took the look it was told of: the next change tells it again.
pub fn fullscreen_looked() {
    FULLSCREEN_STIRRED.store(false, std::sync::atomic::Ordering::SeqCst);
}

fn stir_fullscreen(event: u32) {
    use std::sync::atomic::Ordering::SeqCst;
    let telling = matches!(
        event,
        EVENT_SYSTEM_FOREGROUND
            | EVENT_OBJECT_LOCATIONCHANGE
            | EVENT_SYSTEM_MINIMIZESTART
            | EVENT_OBJECT_DESTROY
            | EVENT_OBJECT_HIDE
            | EVENT_OBJECT_CLOAKED
            | EVENT_OBJECT_REORDER
    );
    if telling && FULLSCREEN_WATCHED.load(SeqCst) && !FULLSCREEN_STIRRED.swap(true, SeqCst) {
        super::shell_window::tell(super::shell_window::ShellEvent::FullscreenStirred);
    }
}

/// The windows of ours a person works in as in an app's: Settings and the
/// license window, by handle.
static WORK_WINDOWS: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(Vec::new());

/// `hwnd` is Settings or the license window, just made. A menu or a panel
/// opened while it is in front gives the keyboard back to it.
pub fn add_work_window(hwnd: HWND) {
    if let Ok(mut windows) = WORK_WINDOWS.lock() {
        windows.push(hwnd.0 as isize);
    }
}

/// A window of ours is gone (`frameless`): Windows may use its handle again.
pub(crate) fn drop_work_window(hwnd: HWND) {
    if let Ok(mut windows) = WORK_WINDOWS.lock() {
        windows.retain(|window| *window != hwnd.0 as isize);
    }
}

/// Whether `hwnd` is one of those ([`add_work_window`]).
pub(crate) fn is_work_window(hwnd: HWND) -> bool {
    WORK_WINDOWS
        .lock()
        .is_ok_and(|windows| windows.contains(&(hwnd.0 as isize)))
}

static WINDOW_CLOSED: std::sync::Mutex<Vec<WindowClosed>> = std::sync::Mutex::new(Vec::new());

/// `closed` runs, on the apps thread, each time a window of another
/// program closes, with its handle. The mirrored tray icons use it:
/// Windows raises no event when an icon goes while the taskbar is hidden,
/// but the app's windows close with it. Peek uses it to drop a closed
/// window's thumbnail. Each caller registers once, at start-up.
pub fn on_window_closed(closed: WindowClosed) {
    if let Ok(mut listeners) = WINDOW_CLOSED.lock() {
        listeners.push(closed);
    }
}

/// Every window of another program a person sees now, top of the z-order
/// first (see `windows::seen_windows`).
pub(crate) fn seen_windows(own_pid: u32) -> Vec<HWND> {
    windows::seen_windows(own_pid)
}

/// Every window of another program on the screen now, tool windows too,
/// top of the z-order first (see `windows::shown_windows`).
pub(crate) fn shown_windows(own_pid: u32) -> Vec<HWND> {
    windows::shown_windows(own_pid)
}

/// Those that can be in the dock's way (see `windows::windows_in_the_way`).
pub(crate) fn windows_in_the_way(own_pid: u32) -> Vec<HWND> {
    windows::windows_in_the_way(own_pid)
}

/// Whether nothing of `hwnd` can be seen (see `windows::wholly_clear`).
pub(crate) fn wholly_clear(hwnd: HWND) -> bool {
    windows::wholly_clear(hwnd)
}

/// Whether `hwnd` is one of Windows' own panes (see
/// `windows::is_shell_pane_window`).
pub(crate) fn is_shell_pane_window(hwnd: HWND) -> bool {
    windows::is_shell_pane_window(hwnd)
}

/// Whether `hwnd` is a top-level window that is open (see
/// `windows::is_open`).
pub(crate) fn is_open(hwnd: HWND) -> bool {
    windows::is_open(hwnd)
}

/// The class of `hwnd`; empty for a window that is gone.
pub(crate) fn class_name(hwnd: HWND) -> String {
    windows::class_name(hwnd)
}

/// Whether `hwnd` is on another virtual desktop, or kept from the screen.
pub(crate) fn is_cloaked(hwnd: HWND) -> bool {
    windows::is_cloaked(hwnd)
}

/// Whether a window of `class` is the shell's (see
/// `windows::is_the_shells`).
pub(crate) fn is_the_shells(class: &str) -> bool {
    windows::is_the_shells(class)
}

/// Whether `hwnd` has an alpha of its own for each pixel (see
/// `windows::blends_by_pixel`).
pub(crate) fn blends_by_pixel(hwnd: HWND) -> bool {
    windows::blends_by_pixel(hwnd)
}

/// Whether `hwnd` is a window the taskbar shows, and not minimised.
pub(crate) fn is_open_app_window(hwnd: HWND) -> bool {
    windows::is_taskbar_window(hwnd) && windows::probe(hwnd) == Some(false)
}

/// The window that shows the wallpaper (see `windows::desktop_window`).
pub(crate) fn desktop_window() -> Option<HWND> {
    windows::desktop_window()
}

/// Whether `hwnd`, of any program, is on the screen now: shown, not
/// minimised, not cloaked, and not the desktop or a taskbar.
pub(crate) fn is_on_screen(hwnd: HWND) -> bool {
    windows::is_on_screen(hwnd, 0)
}

/// Whether `hwnd` is Windows' own desktop.
pub(crate) fn is_desktop(hwnd: HWND) -> bool {
    matches!(windows::class_name(hwnd).as_str(), "Progman" | "WorkerW")
}

/// Whether `hwnd` is the frame Windows puts round a Store app.
pub(crate) fn is_store_frame(hwnd: HWND) -> bool {
    windows::class_name(hwnd) == "ApplicationFrameWindow"
}

/// The process `hwnd` belongs to; 0 for a window that is gone.
pub(crate) fn window_pid(hwnd: HWND) -> u32 {
    windows::window_pid(hwnd)
}

/// The handles (as numbers) of every top-level window there is now.
pub fn top_level_windows() -> Vec<isize> {
    windows::top_level_windows()
        .into_iter()
        .map(|hwnd| hwnd.0 as isize)
        .collect()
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
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed() || hwnd.is_invalid() {
        return;
    }
    stir_fullscreen(event);
    // An overlay that starts after the dock: the dock asked whether an
    // app has the screen before it was there, and nothing else has it ask
    // again (KD-346). One read of the window's styles for any other.
    if event == EVENT_OBJECT_SHOW && crate::win::cover::is_overlay_over_a_screen(hwnd) {
        super::shell_window::tell(super::shell_window::ShellEvent::FullscreenAsk);
    }
    if event == EVENT_OBJECT_SHOW {
        super::behind::came(hwnd);
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        follow_front();
        follow_desktop();
        super::shell_window::look_on_top();
    }
    if event == EVENT_OBJECT_DESTROY {
        // A copy, so a listener never runs under the lock.
        let listeners = WINDOW_CLOSED
            .lock()
            .map(|listeners| listeners.clone())
            .unwrap_or_default();
        for closed in listeners {
            closed(hwnd.0 as isize);
        }
    }
    with_state(|state| {
        let changed = match event {
            EVENT_OBJECT_SHOW
            | EVENT_OBJECT_HIDE
            | EVENT_OBJECT_CLOAKED
            | EVENT_OBJECT_UNCLOAKED
                if is_start(state, hwnd) =>
            {
                if matches!(event, EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED) {
                    debug!("apps: Start closed");
                    state.start_closed_at = Some(Instant::now());
                }
                false
            }
            EVENT_SYSTEM_FOREGROUND => {
                if super::shell_window::is_taskbar(hwnd) {
                    super::shell_window::tell(super::shell_window::ShellEvent::TaskbarInFront);
                }
                let front = front_now(state.own_pid);
                let changed = state.tracker.set_front(front);
                if front == Front::Dock && is_work_window(hwnd) {
                    state.tracker.own_window_in_front(id(hwnd));
                }
                changed
            }
            EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => state
                .tracker
                .set_minimized(id(hwnd), event == EVENT_SYSTEM_MINIMIZESTART),
            EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED => {
                windows::is_taskbar_window(hwnd) && track(state, hwnd)
            }
            EVENT_OBJECT_DESTROY => untrack(state, id(hwnd)),
            // Hidden or cloaked: gone from the taskbar unless still shown.
            _ => is_tracked(state, hwnd) && track(state, hwnd),
        };
        if changed {
            schedule(state);
        }
    });
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = false;
    with_state(|state| {
        if msg == state.shell_hook {
            handled = true;
            let target = HWND(lparam.0 as _);
            let changed = match u32::try_from(wparam.0).unwrap_or(0) {
                HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED => {
                    let front = front_now(state.own_pid);
                    state.tracker.set_front(front)
                }
                HSHELL_FLASH => {
                    // What has the keyboard now decides, not the record.
                    let front = front_now(state.own_pid);
                    state.tracker.set_front(front);
                    let flashed = state.tracker.flash(id(windows::root_owner(target)));
                    if flashed {
                        debug!(?front, "apps: a window asks for attention");
                        // SAFETY: (re)starts our own timer on our own window.
                        unsafe {
                            SetTimer(Some(hwnd), ATTENTION_TIMER, ATTENTION_RECHECK_MS, None)
                        };
                    }
                    flashed
                }
                HSHELL_WINDOWCREATED | HSHELL_REDRAW | HSHELL_WINDOWREPLACED => {
                    !target.is_invalid() && track(state, target)
                }
                HSHELL_WINDOWDESTROYED => untrack(state, id(target)),
                _ => false,
            };
            if changed {
                schedule(state);
            }
        } else if msg == taskbar_created() && msg != 0 {
            // Explorer restarted: read the whole list again.
            handled = true;
            info!("apps: Explorer restarted; reading the windows again");
            reconcile(state);
            schedule(state);
        } else if msg == WM_POWERBROADCAST && wparam.0 == PBT_APMRESUMEAUTOMATIC as usize {
            info!("apps: the PC woke; reading the windows again");
            reconcile(state);
            schedule(state);
        } else if msg == WM_TIMER && wparam.0 == ATTENTION_TIMER {
            handled = true;
            // SAFETY: our own timer on our own window.
            let _ = unsafe { KillTimer(Some(hwnd), ATTENTION_TIMER) };
            let front = front_now(state.own_pid);
            if state.tracker.settle_attention(front) {
                debug!("apps: the window asking for attention has the keyboard now");
                schedule(state);
            }
        } else if msg == WM_TIMER && (wparam.0 == PUBLISH_TIMER || wparam.0 == STARTING_TIMER) {
            handled = true;
            // SAFETY: our own timer on our own window.
            let _ = unsafe { KillTimer(Some(hwnd), wparam.0) };
            publish(state);
        } else if msg == FULLSCREEN_WATCH {
            handled = true;
            follow_front();
            follow_desktop();
        } else if msg == COMMAND {
            handled = true;
            while let Ok(command) = state.commands.try_recv() {
                handle(state, command);
            }
        }
    });
    if handled {
        return LRESULT(0);
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn taskbar_created() -> u32 {
    static MESSAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    // SAFETY: the name is a static wide literal.
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

fn is_tracked(state: &State, hwnd: HWND) -> bool {
    state
        .tracker
        .windows()
        .iter()
        .any(|window| window.id == id(hwnd))
}

/// Reads `hwnd` from Windows and records it, or forgets it if the taskbar
/// would no longer show it. Returns whether the record changed.
fn track(state: &mut State, hwnd: HWND) -> bool {
    match windows::read(hwnd, &mut state.cache, state.own_pid) {
        Some((pid, found)) => {
            state.pids.insert(id(hwnd), pid);
            state.tracker.upsert(seen(&found))
        }
        None => untrack(state, id(hwnd)),
    }
}

fn untrack(state: &mut State, window: u64) -> bool {
    if !state.tracker.remove(window) {
        return false;
    }
    if let Some(pid) = state.pids.remove(&window)
        && !state.pids.values().any(|&other| other == pid)
    {
        state.cache.forget(pid);
    }
    true
}

fn seen(found: &windows::Found) -> Seen {
    Seen {
        id: id(found.hwnd),
        identity: found.identity.clone(),
        title: found.title.clone(),
        minimized: found.minimized,
    }
}

/// Reads every window again (at start, after Explorer restarts or the PC
/// wakes): the record keeps known windows in place.
fn reconcile(state: &mut State) {
    let found = windows::taskbar_windows(&mut state.cache, state.own_pid);
    state.pids.clear();
    for window in &found {
        state
            .pids
            .insert(id(window.hwnd), windows::window_pid(window.hwnd));
    }
    // Top of the z-order first: the oldest window is the lowest.
    state
        .tracker
        .reconcile(found.iter().rev().map(seen).collect());
    let front = front_now(state.own_pid);
    state.tracker.set_front(front);
}

/// Whether `hwnd` is the Start menu's window. Checked fully once (the
/// class first, so other windows cost almost nothing), then remembered.
fn is_start(state: &mut State, hwnd: HWND) -> bool {
    if state.start == Some(hwnd) {
        return true;
    }
    if windows::is_start_window(hwnd) {
        state.start = Some(hwnd);
        return true;
    }
    false
}

/// The Start button: presses the Windows key, as the button on the taskbar
/// does, unless that click already closed Start.
fn toggle_start(state: &State) {
    let open = state.start.is_some_and(windows::is_shown);
    let closed_ago = state.start_closed_at.map(|at| at.elapsed());
    debug!(
        open,
        ?closed_ago,
        known = state.start.is_some(),
        "apps: Start button"
    );
    if !start_needs_press(open, closed_ago) {
        debug!(
            ?closed_ago,
            "apps: Start just closed with this click; left closed"
        );
        return;
    }
    if !crate::win::start::toggle_start_menu() {
        warn!("apps: Windows did not take the Start key press");
    }
}

/// Closes Start, or Windows' search, for something of ours that opens. While
/// one of them is open Windows gives no other program the keyboard, so ours
/// can't simply take it, as an app on the taskbar would. `true` when one was
/// open and goes.
fn close_start(state: &mut State) -> bool {
    let start = state.start.is_some_and(windows::is_shown);
    // SAFETY: plain query.
    let search = !start && windows::is_search_window(unsafe { GetForegroundWindow() });
    if !(start || search) {
        return false;
    }
    // A second press before the first has done its work would open it again.
    if state
        .start_sent_away
        .is_some_and(|at| at.elapsed() < START_GOES_WITHIN)
    {
        return true;
    }
    state.start_sent_away = Some(Instant::now());
    debug!(start, search, "apps: Windows' Start goes for ours");
    let sent = if start {
        crate::win::start::toggle_start_menu()
    } else {
        crate::win::start::close_search()
    };
    if !sent {
        warn!("apps: Windows did not take the key that closes Start");
    }
    sent
}

/// Whether `hwnd` is Windows' Start or its search.
#[must_use]
pub fn is_start_or_search(hwnd: HWND) -> bool {
    windows::is_start_window(hwnd) || windows::is_search_window(hwnd)
}

/// Whether Windows' Start or its search is open, in front of everything of
/// ours: Windows keeps them above every topmost window.
#[must_use]
pub fn start_is_open() -> bool {
    // SAFETY: plain query.
    let front = unsafe { GetForegroundWindow() };
    is_start_or_search(front) && windows::is_shown(front)
}

fn id(hwnd: HWND) -> u64 {
    hwnd.0 as usize as u64
}

/// The window a UI id (see `id`) names.
#[must_use]
pub fn hwnd_of(id: u64) -> HWND {
    HWND(usize::try_from(id).unwrap_or(0) as _)
}

/// Tells the dock about this burst of changes once it settles (a frame).
fn schedule(state: &State) {
    let ms = u32::try_from(PUBLISH_AFTER.as_millis()).unwrap_or(15);
    // SAFETY: starts our own timer on our own window, unless running.
    unsafe { SetTimer(Some(state.hwnd), PUBLISH_TIMER, ms, None) };
}

/// What has the keyboard now, read from Windows: a dialog counts as its
/// app's window, a hung app's stand-in as the hung window.
fn front_now(own_pid: u32) -> Front {
    // SAFETY: plain query.
    let front = unsafe { GetForegroundWindow() };
    if front.is_invalid() {
        return Front::Nothing;
    }
    let root = windows::taskbar_owner(front);
    if windows::window_pid(root) == own_pid {
        Front::Dock
    } else {
        Front::Window(id(root))
    }
}

/// Sends the dock its apps, if they changed.
fn publish(state: &mut State) {
    let (tracker, index, names) = (&state.tracker, &state.index, &mut state.names);
    let windows: Vec<OpenWindow> = tracker
        .windows()
        .iter()
        .map(|window| open_window(index, names, window))
        .collect();
    state.apps = state
        .arranger
        .arrange(&state.pins.list, &windows, state.tracker.shown_front());
    see_comebacks(state);
    let now = Instant::now();
    let apps = &state.apps;
    state.starting.retain(|key, starting| {
        apps.iter()
            .find(|app| &app.key == key)
            .is_some_and(|app| starting.pending(now, app.windows.len()))
    });
    if let Some(left) = state
        .starting
        .values()
        .map(|starting| starting.left(now))
        .min()
    {
        // Rounded up, so the timer never fires a moment early.
        let ms = u32::try_from(left.as_millis())
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        // SAFETY: (re)starts our own timer on our own window.
        unsafe { SetTimer(Some(state.hwnd), STARTING_TIMER, ms, None) };
    }
    let views: Vec<AppView> = state.apps.iter().map(|app| view(state, app)).collect();
    if views != state.views {
        state.views.clone_from(&views);
        (state.listener.apps)(views);
    }
    send_icons(state);
}

/// Before the apps that were starting are done with it.
fn see_comebacks(state: &mut State) {
    let opened: Vec<Opened<'_>> = state
        .apps
        .iter()
        .filter(|app| !app.windows.is_empty())
        .map(|app| Opened {
            key: &app.key,
            pids: app
                .windows
                .iter()
                .filter(|&&window| !windows::is_in_shared_process(hwnd_of(window)))
                .filter_map(|window| state.pids.get(window).copied())
                .collect(),
            asked: state.starting.contains_key(&app.key),
        })
        .collect();
    state.comebacks.look(&opened, Instant::now());
}

/// A window as the dock lists it. Its app is named as Windows names it:
/// the Start menu's name, else the one the app gave its windows or its
/// program's description, else the program's file name.
fn open_window(
    index: &AppIndex,
    names: &mut Names,
    window: &crate::tracker::Tracked,
) -> OpenWindow {
    let entry = index.find(&window.identity);
    let app_name = match entry {
        Some(entry) => entry.name.clone(),
        None => index
            .is_built()
            .then(|| names.unlisted(hwnd_of(window.id), &window.identity))
            .flatten()
            .or_else(|| {
                window
                    .identity
                    .exe
                    .as_deref()
                    .and_then(std::path::Path::file_stem)
                    .map(|stem| stem.to_string_lossy().into_owned())
            })
            .or_else(|| (!window.title.is_empty()).then(|| window.title.clone()))
            .unwrap_or_else(|| "Window".to_owned()),
    };
    let launch = entry
        .map(|entry| Launch::AppsFolder {
            aumid: entry.app_id.clone(),
        })
        .or_else(|| window.identity.exe.clone().map(|path| Launch::Exe { path }));
    OpenWindow {
        id: window.id,
        identity: window.identity.clone(),
        title: window.title.clone(),
        app_name,
        launch,
        minimized: window.minimized,
        attention: window.attention,
    }
}

fn view(state: &State, app: &DockApp) -> AppView {
    AppView {
        key: app.key.clone(),
        name: app.name.clone(),
        pinned: app.pinned,
        active: app.active,
        attention: app.attention,
        starting: state.starting.contains_key(&app.key),
        came_back: state.comebacks.is_back(&app.key),
        windows: app
            .windows
            .iter()
            .filter_map(|&wid| {
                state
                    .tracker
                    .windows()
                    .iter()
                    .find(|window| window.id == wid)
            })
            .map(|window| WindowView {
                id: window.id,
                identity: window.identity.clone(),
                // One without a title goes by its app's name, everywhere.
                title: if window.title.is_empty() {
                    app.name.clone()
                } else {
                    window.title.clone()
                },
                minimized: window.minimized,
            })
            .collect(),
    }
}

fn send_icons(state: &mut State) {
    let sent = &mut state.icons_sent;
    let new = state.apps.iter().filter(|app| sent.insert(app.key.clone()));
    let new: Vec<&DockApp> = new.collect();
    if new.is_empty() {
        return;
    }
    let (started, asked) = (Instant::now(), new.len());
    let background = QUIET.with(Background::on);
    let read = |app: &DockApp| {
        hurry();
        let sources = shell::icon_sources(&app.identity, app.launch.as_ref(), &state.index);
        let png = shell::icon_png(&sources, state.icon_px);
        if png.is_none() {
            debug!(app = %app.name, "apps: no icon");
        }
        Some((app.key.clone(), png?))
    };
    in_parts(new, ICONS_EVERY, read, |icons| {
        (state.listener.icons)(icons);
    });
    debug!(
        asked,
        ms = started.elapsed().as_millis(),
        background,
        "apps: icons read"
    );
}

fn handle(state: &mut State, command: Command) {
    match command {
        Command::SetPins(pins) => {
            if state.pins.show(pins) {
                publish(state);
            }
        }
        Command::SetIconSize(px) => {
            if px != state.icon_px {
                state.icon_px = px;
                state.icons_sent.clear();
                send_icons(state);
            }
        }
        Command::Click(key, input) => {
            click(state, &key, input);
        }
        Command::Shortcut(slot, how) => shortcut(state, slot, how),
        Command::Launch(key) => {
            if let Some(app) = state.apps.iter().find(|app| app.key == key) {
                let windows = app.windows.len();
                let another = windows > 0;
                start(
                    app.launch.clone(),
                    app.identity.clone(),
                    &app.name,
                    another,
                    false,
                );
                mark_starting(state, key, windows);
            }
        }
        Command::Windows(key, action) => act_on_windows(state, &key, action),
        Command::ReturnKeyboard => give_keyboard_back(state),
        Command::FocusWindow(window) => {
            bring_forward(state, window, Asked::ByName);
        }
        Command::CloseWindow(window) => close(window),
        Command::CloseApp(key) => {
            if let Some(app) = state.apps.iter().find(|app| app.key == key) {
                app.windows.iter().copied().for_each(close);
            }
        }
        Command::Pin(place, app) => pin(state, place, app),
        Command::Drag(key, end) => drag(state, &key, end),
        Command::Unpin(place, key) => unpin(state, place, &key),
        Command::PinListed(app) => {
            let place = state.pins.place();
            pin(state, place, app);
        }
        Command::PinShown(key, on) => {
            let place = state.pins.place();
            if !on {
                unpin(state, place, &key);
            } else if let Some(app) = to_pin(state, &key) {
                pin(state, place, app);
            } else {
                // Nothing known to start it with: its menu offers no pin
                // either.
                info!("apps: nothing to pin for that app");
            }
        }
        Command::PutIn(app, to) => put_in(state, app, to),
        Command::TakeBack(place, before) => take_back(state, place, before),
        Command::OpenJump(item) => {
            std::thread::spawn(move || {
                com_thread(|| {
                    if let Err(err) = jumplist::open(&item) {
                        warn!(%err, "apps: could not open a jump list item");
                    }
                });
            });
        }
        Command::EndTask(key) => end_app(state, &key),
        Command::Menu(key, reply) => {
            let _ = reply.send(menu(state, &key));
        }
        Command::Views(reply) => {
            let _ = reply.send(state.views.clone());
        }
        Command::Start => toggle_start(state),
        Command::CloseStart => {
            close_start(state);
        }
        Command::ShowDesktop => show_desktop(),
    }
}

/// A menu, a panel or the dock itself is done with the keyboard: it goes to
/// the window that had it, unless another program has taken it since.
fn give_keyboard_back(state: &mut State) {
    let front = front_now(state.own_pid);
    let to = state.tracker.returns_to(|window| {
        let hwnd = hwnd_of(window);
        let hidden = is_work_window(hwnd) && !windows::is_shown(hwnd);
        can_have_it_back(windows::probe(hwnd), hidden)
    });
    let Some(window) = to.filter(|_| front == Front::Dock) else {
        debug!(?front, "apps: the dock has no keyboard to give back");
        return;
    };
    let ours = is_work_window(hwnd_of(window));
    let given = if ours {
        crate::win::popup::take_foreground(hwnd_of(window));
        // SAFETY: takes no arguments.
        unsafe { GetForegroundWindow() == hwnd_of(window) }
    } else {
        bring_forward(state, window, Asked::GiveBack)
    };
    if given {
        info!(ours, "apps: keyboard given back to the window that had it");
    } else {
        info!(
            ours,
            "apps: keyboard not taken back by the window that had it"
        );
    }
}

/// The dock's apps as they are, for a change to be undone.
fn as_it_is(state: &State) -> AppsBefore {
    AppsBefore {
        pins: state.pins.list.clone(),
        order: state.arranger.order().to_vec(),
    }
}

/// Edit dock put an app in, at place `to` or behind the last pinned one.
fn put_in(state: &mut State, app: PutIn, to: Option<usize>) {
    let before = as_it_is(state);
    let (key, app) = match app {
        PutIn::Shown(key) => {
            let app = to_pin(state, &key);
            (key, app)
        }
        PutIn::Listed(app) => (app.identity.key(), Some(app)),
    };
    let pinned = |pins: &[PinnedApp]| pins.iter().any(|pin| pin.identity.key() == key);
    let was_pinned = pinned(&before.pins);
    if !was_pinned {
        let Some(app) = app else {
            info!("apps: nothing to pin for that app");
            return;
        };
        state.pins.list.push(app);
    } else if to.is_none() {
        return;
    }
    state.arranger.put(&key, to, &before.pins);
    state.arranger.order_pins(&mut state.pins.list);
    if was_pinned && before.order == state.arranger.order() {
        return;
    }
    info!(at = ?to, was_pinned, "apps: put in the dock");
    (state.listener.changing)(state.pins.place(), before);
    let save = state.pins.changed();
    (state.listener.pins)(save);
    publish(state);
}

/// Undo: `place` has the pinned apps, and the dock the order, it had.
fn take_back(state: &mut State, place: Option<SceneId>, before: AppsBefore) {
    let AppsBefore { pins, order } = before;
    if place == state.pins.place() {
        state.arranger.restore(order);
    }
    let save = state.pins.change_in(place, |list| {
        let other = *list != pins;
        *list = pins;
        other
    });
    info!(?place, saved = save.is_some(), "apps: a change taken back");
    if let Some(save) = save {
        (state.listener.pins)(save);
    }
    publish(state);
}

/// Takes the pin of the app with this key off in `place`.
fn unpin(state: &mut State, place: Option<SceneId>, key: &str) {
    let before = as_it_is(state);
    let shown = place == state.pins.place();
    let save = state.pins.change_in(place, |pins| {
        let before = pins.len();
        pins.retain(|pin| pin.identity.key() != key);
        pins.len() != before
    });
    if let Some(save) = save {
        info!(?place, "apps: unpinned an app");
        if shown {
            (state.listener.changing)(place, before);
        }
        (state.listener.pins)(save);
        publish(state);
    }
}

/// What pinning the app with this key keeps: a running app with a known
/// way to start it that isn't pinned yet.
fn to_pin(state: &State, key: &str) -> Option<PinnedApp> {
    let app = state.apps.iter().find(|app| app.key == key)?;
    let launch = app.launch.clone().filter(|_| !app.pinned)?;
    Some(PinnedApp {
        name: app.name.clone(),
        identity: app.identity.clone(),
        launch,
    })
}

fn pin(state: &mut State, place: Option<SceneId>, app: PinnedApp) {
    let shown = place == state.pins.place();
    let arranger = &state.arranger;
    let save = state.pins.change_in(place, |pins| {
        let key = app.identity.key();
        if pins.iter().any(|pin| pin.identity.key() == key) {
            return false;
        }
        pins.push(app);
        // Pinned where it is, as on the taskbar, not moved to the end. The
        // order on screen says nothing about a Scene put away.
        if shown {
            arranger.order_pins(pins);
        }
        true
    });
    if let Some(save) = save {
        info!(?place, "apps: pinned an app");
        (state.listener.pins)(save);
        publish(state);
    }
}

/// Moves a dragged app and saves the pins' new order; a cancelled drag
/// moves nothing. Each drag is logged: the app, where it was, where it
/// went and what happened.
fn drag(state: &mut State, key: &str, end: DragEnd) {
    let from = state.apps.iter().position(|app| app.key == key);
    let to = match end {
        DragEnd::Dropped(to) | DragEnd::Keyboard(to) => to,
        DragEnd::Escape | DragEnd::Outside | DragEnd::Lost => {
            info!(
                app = key,
                ?from,
                ?end,
                result = "cancelled, nothing moved",
                "apps: drag"
            );
            return;
        }
    };
    let before = as_it_is(state);
    let Some((from, to)) = state.arranger.move_to(key, to) else {
        info!(
            app = key,
            ?end,
            result = "the app has left the dock",
            "apps: drag"
        );
        return;
    };
    let saved = state.arranger.order_pins(&mut state.pins.list);
    if from != to {
        (state.listener.changing)(state.pins.place(), before);
    }
    if saved {
        (state.listener.pins)(state.pins.changed());
    }
    let result = if from == to { "unchanged" } else { "moved" };
    info!(
        app = key,
        from,
        to,
        ?end,
        pins_saved = saved,
        result,
        "apps: drag"
    );
    publish(state);
}

fn menu(state: &State, key: &str) -> Option<AppMenu> {
    let app = state.apps.iter().find(|app| app.key == key)?;
    let app_id = app.identity.aumid.clone().or_else(|| {
        state
            .index
            .find(&app.identity)
            .map(|entry| entry.app_id.clone())
    });
    let end_task = !app.windows.is_empty() && end_task::enabled();
    debug!(app = %app.name, end_task, "apps: menu");
    Some(AppMenu {
        key: app.key.clone(),
        place: state.pins.place(),
        name: app.name.clone(),
        pinned: app.pinned,
        to_pin: to_pin(state, key),
        windows: app.windows.len(),
        app_id,
        // Not read here: nothing on this thread waits for Windows' list.
        jump: JumpList::default(),
        end_task,
    })
}

/// End task: ends the processes of the app's windows as they are now.
fn end_app(state: &State, key: &str) {
    let Some(app) = state.apps.iter().find(|app| app.key == key) else {
        return;
    };
    let windows: Vec<HWND> = app.windows.iter().copied().map(hwnd_of).collect();
    let ended = end_task::end(&windows, state.own_pid);
    info!(
        app = key,
        pids = ended.found,
        ended = ended.gone,
        kept = ended.kept,
        kept_ours = ended.kept_ours,
        kept_shell = ended.kept_shell,
        kept_unknown = ended.kept_unknown,
        kept_pids = ?ended.kept_pids,
        own_pid = state.own_pid,
        refused = ended.refused,
        "apps: end task"
    );
}

/// Asks Explorer to show the desktop, or to bring the windows back, on a
/// short-lived thread: a hung Explorer must not hold the service.
fn show_desktop() {
    let spawned = std::thread::Builder::new()
        .name("show-desktop".into())
        .spawn(|| {
            com_thread(|| match shell::toggle_desktop() {
                Ok(()) => info!("apps: show desktop"),
                Err(err) => warn!(%err, "apps: Windows did not show the desktop"),
            });
        });
    if let Err(err) = spawned {
        warn!(%err, "apps: no thread for show desktop");
    }
}

/// Runs `f` with COM set up on this (new) thread.
fn com_thread(f: impl FnOnce()) {
    // SAFETY: first COM call on a fresh thread that ends after `f`.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    f();
}

/// Shows `key` as starting from now, with `windows` open, and tells the UI.
fn mark_starting(state: &mut State, key: String, windows: usize) {
    state.starting.insert(
        key,
        Starting {
            since: Instant::now(),
            windows,
        },
    );
    publish(state);
}

/// Starts an app on a short-lived thread: the shell can take a moment.
fn start(launch: Option<Launch>, identity: Identity, name: &str, another: bool, elevated: bool) {
    info!(app = %name, another, elevated, "apps: launching");
    let spawned = std::thread::Builder::new()
        .name("launch".into())
        .spawn(move || {
            com_thread(|| {
                if let Err(err) = shell::launch(launch.as_ref(), &identity, another, elevated) {
                    warn!(%err, "apps: could not launch the app");
                }
            });
        });
    if let Err(err) = spawned {
        warn!(%err, "apps: could not start the launch thread");
    }
}

/// Win+1 to Win+0 (`docs/dock-behaviour.md`, "Keyboard"): the app in
/// that slot, decided and done as a click on it with the keys that stand
/// for the press.
fn shortcut(state: &mut State, slot: u8, how: AppKeys) {
    let app = usize::from(slot)
        .checked_sub(1)
        .and_then(|at| state.apps.get(at));
    let Some(app) = app else {
        info!(
            slot,
            ?how,
            result = "no app in that slot",
            "shortcuts: Win+N"
        );
        return;
    };
    let key = app.key.clone();
    let Some(input) = how.click(!app.windows.is_empty()) else {
        return;
    };
    if let Some((decision, result)) = click(state, &key, input) {
        info!(slot, ?how, ?decision, result, "shortcuts: Win+N");
    }
}

/// A click on an app: reads Windows now, decides, acts, and logs all
/// three (`docs/dock-behaviour.md`, "How the dock knows"). Returns the
/// decision and what came of it, unless the app is gone.
fn click(state: &mut State, key: &str, input: ClickInput) -> Option<(Decision, &'static str)> {
    let Some(app) = state.apps.iter().find(|app| app.key == key) else {
        info!(key, "apps: click on an app that is gone; nothing to do");
        return None;
    };
    let (name, windows) = (app.name.clone(), app.windows.clone());
    let now = Instant::now();
    let front = front_now(state.own_pid);
    let probes: Vec<Probe> = windows
        .iter()
        .map(|&window| Probe {
            id: window,
            minimized: windows::probe(hwnd_of(window)),
        })
        .collect();
    let (live, drift) = state.tracker.live(front, &probes, now);
    if !drift.is_empty() {
        info!(?drift, "apps: the record was behind Windows; Windows wins");
    }
    let decision = decide(&live, input);
    // As for a press on the taskbar, whatever the press does.
    flyout_goes(state);
    let result = match decision {
        Decision::Launch { another, elevated } => {
            let starting = state
                .starting
                .get(key)
                .is_some_and(|starting| starting.pending(now, 0));
            if starting && !another && !elevated {
                "ignored: still starting"
            } else {
                let app = state.apps.iter().find(|app| app.key == key);
                if let Some(app) = app {
                    let count = app.windows.len();
                    start(
                        app.launch.clone(),
                        app.identity.clone(),
                        &name,
                        another,
                        elevated,
                    );
                    mark_starting(state, key.to_owned(), count);
                }
                "starting"
            }
        }
        Decision::Focus(window) => {
            if bring_forward(state, window, Asked::ByName) {
                "brought to the front"
            } else {
                "Windows kept another window in front"
            }
        }
        Decision::Minimize(window) => {
            state.tracker.expect(window, true, now);
            // SAFETY: plain call on a window handle; async so a hung app
            // can't block us.
            let _ = unsafe { ShowWindowAsync(hwnd_of(window), SW_MINIMIZE) };
            if windows::is_hung(hwnd_of(window)) {
                "asked; the app is not responding"
            } else {
                "minimising"
            }
        }
        Decision::Previews => "previews",
        Decision::Nothing(why) => why,
    };
    (state.listener.clicked)(key.to_owned(), decision == Decision::Previews);
    info!(
        app = %name,
        ?front,
        windows = ?live.windows,
        live_front = ?live.front,
        ctrl = input.ctrl,
        shift = input.shift,
        middle = input.middle,
        ?decision,
        result,
        "apps: click"
    );
    schedule(state);
    Some((decision, result))
}

/// The window menu's choice, on each of the app's windows as they are now.
fn act_on_windows(state: &mut State, key: &str, action: WindowAction) {
    let Some(app) = state.apps.iter().find(|app| app.key == key) else {
        return;
    };
    let windows = app.windows.clone();
    info!(app = %app.name, ?action, windows = windows.len(), "apps: window menu");
    let now = Instant::now();
    for &window in &windows {
        let hwnd = hwnd_of(window);
        let show = match action {
            WindowAction::Close => {
                close(window);
                continue;
            }
            WindowAction::Restore => SW_RESTORE,
            WindowAction::Minimize => SW_MINIMIZE,
            WindowAction::Maximize => SW_MAXIMIZE,
        };
        state
            .tracker
            .expect(window, action == WindowAction::Minimize, now);
        // SAFETY: plain call on a window handle; async so a hung app can't
        // block us.
        let _ = unsafe { ShowWindowAsync(hwnd, show) };
    }
    if action != WindowAction::Minimize
        && action != WindowAction::Close
        && let Some(&last) = windows.last()
    {
        bring_forward(state, last, Asked::ByName);
    }
}

/// How long a window is given to be in front after the ask: a restore is
/// posted to its own program, which answers in its own time.
const FRONT_WAIT: Duration = Duration::from_millis(120);
/// And after Windows' own switch, which restores the window itself.
const SWITCH_WAIT: Duration = Duration::from_millis(250);
/// How long one of Windows' flyouts is given to go.
const FLYOUT_WAIT: Duration = Duration::from_millis(300);
/// How often the window in front is read while waiting.
const FRONT_LOOK: Duration = Duration::from_millis(10);

/// Why a window is brought forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// The person asked for this window.
    ByName,
    /// The dock is done with the keyboard. Nobody asked for the window, so
    /// one that came forward meanwhile is not covered with it.
    GiveBack,
}

/// Closes what Windows has open over the apps and holds the keyboard with:
/// Start, its search, quick settings with the Wi-Fi list, the notification
/// center. A press on the dock takes the keyboard from nobody, so they stay
/// open, and while one is Windows lets no other window in front: the one
/// that was picked came up behind it (KD-691, KD-693).
fn flyout_goes(state: &mut State) {
    // SAFETY: plain query.
    let front = unsafe { GetForegroundWindow() };
    if windows::is_flyout(front) {
        if !crate::win::start::close_flyout() {
            warn!("apps: Windows did not take the key that closes its flyout");
            return;
        }
    } else if !close_start(state) {
        return;
    }
    let began = Instant::now();
    loop {
        // SAFETY: as above.
        let held = unsafe { GetForegroundWindow() };
        let still = windows::is_flyout(held)
            || is_start_or_search(held)
            || state.start.is_some_and(windows::is_shown);
        if !still || began.elapsed() >= FLYOUT_WAIT {
            debug!(
                ms = began.elapsed().as_millis(),
                gone = !still,
                "apps: Windows' flyout goes for the window that was asked for"
            );
            return;
        }
        std::thread::sleep(FRONT_LOOK);
    }
}

/// Brings a window to the front, restoring it if minimised, and records
/// that the dock asked for it. Returns whether it is in front now: read
/// from Windows, not taken from its answer to the ask.
///
/// For the window of a program that runs as administrator (Task Manager)
/// Windows says yes to the ask and does nothing, and it does not let a
/// program with ordinary rights restore such a window at all. The click
/// was then logged as "brought to the front" with nothing on the screen
/// (KD-337). Where the window is not in front a moment after the ask, it
/// is switched to the way Alt+Tab does it: Windows restores and activates
/// it itself, whoever runs it.
fn bring_forward(state: &mut State, window: u64, asked: Asked) -> bool {
    let hwnd = hwnd_of(window);
    if asked == Asked::ByName {
        flyout_goes(state);
    }
    state.tracker.expect(window, false, Instant::now());
    // SAFETY: plain query on a window handle; a stale handle just fails.
    if unsafe { IsIconic(hwnd) }.as_bool() {
        // SAFETY: as above; async so a hung app can't block us.
        let _ = unsafe { ShowWindowAsync(hwnd, SW_RESTORE) };
    }
    let agreed = crate::win::popup::take_foreground(hwnd);
    let mut front = agreed && comes_forward(state.own_pid, window, FRONT_WAIT);
    if !front && asked == Asked::GiveBack {
        // SAFETY: takes no arguments.
        let work = is_work_window(unsafe { GetForegroundWindow() });
        if gives_way(front_now(state.own_pid), window, work) {
            info!("apps: another window came forward meanwhile; the keyboard stays with it");
            return false;
        }
    }
    if !front {
        // SAFETY: plain call on a window handle; a stale handle just fails.
        unsafe { SwitchToThisWindow(hwnd, true) };
        front = comes_forward(state.own_pid, window, SWITCH_WAIT);
        info!(
            agreed,
            front, "apps: the window was not in front after the ask; switched to as Alt+Tab does"
        );
    }
    if !front {
        warn!("apps: Windows did not bring the window to the front");
    }
    front
}

/// Waits up to `within` for `window` to be in front ([`came_forward`]).
fn comes_forward(own_pid: u32, window: u64, within: Duration) -> bool {
    let began = Instant::now();
    loop {
        // SAFETY: plain query on a window handle; a stale handle reads false.
        let minimised = unsafe { IsIconic(hwnd_of(window)) }.as_bool();
        if came_forward(front_now(own_pid), window, minimised) {
            return true;
        }
        if began.elapsed() >= within {
            return false;
        }
        std::thread::sleep(FRONT_LOOK);
    }
}

/// Asks a window to close, as its title bar's close button would.
fn close(window: u64) {
    // SAFETY: posting to another window; a stale handle just fails.
    let _ = unsafe {
        PostMessageW(
            Some(hwnd_of(window)),
            WM_SYSCOMMAND,
            WPARAM(SC_CLOSE as usize),
            LPARAM(0),
        )
    };
}
