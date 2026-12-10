//! Apps in the dock, on Windows: finds the windows the taskbar would show,
//! keeps the dock's list current, and does what the dock asks (focus,
//! launch, minimise, close, pin).
//!
//! It all runs on one thread of its own that sleeps in its message loop.
//! The shell tells it when a window is created, destroyed, retitled or
//! flashes; WinEvent hooks tell it when one is shown, hidden, cloaked,
//! minimised or brought to the front. A burst of events is handled once,
//! a moment after it ends, and the dock only hears about real changes.

mod shell;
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
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use ::windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DispatchMessageW, EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GetMessageW,
    HSHELL_WINDOWACTIVATED, IsIconic, KillTimer, MSG, OBJID_WINDOW, PostMessageW, RegisterClassW,
    RegisterShellHookWindow, RegisterWindowMessageW, SC_CLOSE, SW_MINIMIZE, SW_RESTORE,
    SetForegroundWindow, SetTimer, ShowWindowAsync, TranslateMessage, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_SYSCOMMAND, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_POPUP,
};
use ::windows::core::w;
use tracing::{debug, info, warn};

use self::shell::AppIndex;
pub use self::shell::RecentFile;
use self::windows::ProcessCache;
use crate::apps::{
    Arranger, Click, DockApp, Identity, Launch, OpenWindow, PinnedApp, Starting, click,
    start_needs_press,
};

/// Events this close together are handled as one.
const SETTLE: Duration = Duration::from_millis(30);
const REFRESH_TIMER: usize = 1;
/// Fires when the app started longest ago stops counting as starting.
const STARTING_TIMER: usize = 2;
/// Posted to the thread's window when a command is waiting.
const COMMAND: u32 = WM_APP + 0x41;
/// Shell hook codes missing from the bindings (`winuser.h`).
const HSHELL_RUDEAPPACTIVATED: u32 = 0x8004;
const HSHELL_FLASH: u32 = 0x8006;
/// Recent files shown in an app's menu.
pub const MAX_RECENT: u32 = 8;

/// One window of an app, as the dock shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowView {
    pub id: u64,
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
    pub windows: Vec<WindowView>,
}

/// What an app's right-click menu offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppMenu {
    pub key: String,
    pub name: String,
    pub pinned: bool,
    /// Something to pin: a running app with a known way to start it.
    pub can_pin: bool,
    pub windows: usize,
    pub recent: Vec<RecentFile>,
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
    /// The pinned apps changed (pinned, unpinned, or imported): save them.
    pub pins: Box<dyn Fn(Vec<PinnedApp>) + Send>,
}

/// Something the dock asks for.
#[derive(Debug)]
pub enum Command {
    /// The pinned apps changed in the settings file.
    SetPins(Vec<PinnedApp>),
    /// Icons are needed at this size now (dock size or display scale
    /// changed): every icon is made again.
    SetIconSize(u32),
    /// A click on an app: focus, step through, minimise or launch.
    Click(String),
    /// Start another copy, whatever is running.
    Launch(String),
    FocusWindow(u64),
    CloseWindow(u64),
    /// Close every window of an app.
    CloseApp(String),
    Pin(String),
    Unpin(String),
    /// Open a file from an app's recent files.
    OpenRecent(String),
    Menu(String, Sender<Option<AppMenu>>),
    /// Every window the dock shows, for the window previews.
    Windows(Sender<Vec<AppView>>),
    /// The Start button: opens Start, or closes it.
    Start,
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
        pins: Vec<PinnedApp>,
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
    pins: Vec<PinnedApp>,
    arranger: Arranger,
    cache: ProcessCache,
    index: AppIndex,
    /// Open windows, oldest first.
    windows: Vec<OpenWindow>,
    apps: Vec<DockApp>,
    views: Vec<AppView>,
    foreground: Option<u64>,
    /// Windows most recently in front first.
    recent: Vec<u64>,
    attention: HashSet<u64>,
    /// Apps started from the dock that have no new window yet, by key.
    starting: HashMap<String, Starting>,
    /// The Start menu's window, once seen, and when it last closed.
    start: Option<HWND>,
    start_closed_at: Option<Instant>,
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
            f(state);
        }
    });
}

fn run(
    pins: Vec<PinnedApp>,
    import_taskbar_pins: bool,
    icon_px: u32,
    listener: Listener,
    commands: Receiver<Command>,
    ready: &Sender<isize>,
) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    // The first pass (finding apps, their names and icons) runs while
    // WebView2 starts. In background mode it gets only CPU and disk time
    // nothing else wants, so it never slows the dock onto the screen.
    set_background(true);
    let Some(hwnd) = create_window() else {
        warn!("apps: could not create the service window; the dock shows no apps");
        set_background(false);
        return;
    };
    // SAFETY: registers our hidden window for shell notifications.
    let hooked = unsafe { RegisterShellHookWindow(hwnd) }.as_bool();
    // SAFETY: a static string.
    let shell_hook = unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) };
    install_hooks();
    STATE.set(Some(State {
        hwnd,
        own_pid: std::process::id(),
        shell_hook,
        pins,
        arranger: Arranger::default(),
        cache: ProcessCache::default(),
        index: AppIndex::default(),
        windows: Vec::new(),
        apps: Vec::new(),
        views: Vec::new(),
        foreground: None,
        recent: Vec::new(),
        attention: HashSet::new(),
        starting: HashMap::new(),
        start: None,
        start_closed_at: None,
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
        state.foreground = foreground_window(state.own_pid);
        refresh(state);
        // Names and icons from Start for apps that aren't pinned. Built after
        // the first list so the dock fills in at once.
        let started = std::time::Instant::now();
        state.index = AppIndex::build();
        info!(
            ms = started.elapsed().as_millis(),
            shell_hook = hooked,
            "apps: ready"
        );
        state
            .icons_sent
            .retain(|key| state.apps.iter().any(|app| &app.key == key && app.pinned));
        refresh(state);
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
            .iter()
            .any(|known| known.identity.key() == pin.identity.key())
        {
            state.pins.push(pin);
        }
    }
    (state.listener.pins)(state.pins.clone());
}

/// Background mode lowers this thread's CPU, disk and memory priority
/// below every normal thread on the PC, the dock's start-up included.
fn set_background(on: bool) {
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
    unsafe {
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
    .ok()
}

fn install_hooks() {
    let ranges = [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ];
    for (min, max) in ranges {
        // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
        // out-of-context hooks need no DLL and call back on this thread.
        let hook = unsafe {
            SetWinEventHook(
                min,
                max,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            warn!(min, max, "apps: a window event hook failed");
        }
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
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF.cast_signed() || hwnd.is_invalid() {
        return;
    }
    with_state(|state| match event {
        EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED | EVENT_OBJECT_UNCLOAKED
            if is_start(state, hwnd) =>
        {
            if matches!(event, EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED) {
                debug!("apps: Start closed");
                state.start_closed_at = Some(Instant::now());
            }
        }
        EVENT_SYSTEM_FOREGROUND => set_foreground(state, hwnd),
        EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED => {
            if windows::is_taskbar_window(hwnd) {
                schedule(state);
            }
        }
        // A window we show went away or changed state.
        _ => {
            if state.windows.iter().any(|window| window.id == id(hwnd)) {
                schedule(state);
            }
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
            match u32::try_from(wparam.0).unwrap_or(0) {
                HSHELL_WINDOWACTIVATED | HSHELL_RUDEAPPACTIVATED => set_foreground(state, target),
                HSHELL_FLASH => {
                    if !really_in_front(target) && state.attention.insert(id(target)) {
                        debug!("apps: a window asks for attention");
                        schedule(state);
                    }
                }
                _ => schedule(state),
            }
        } else if msg == WM_TIMER && (wparam.0 == REFRESH_TIMER || wparam.0 == STARTING_TIMER) {
            handled = true;
            // SAFETY: our own timer on our own window.
            let _ = unsafe { KillTimer(Some(hwnd), wparam.0) };
            refresh(state);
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

fn id(hwnd: HWND) -> u64 {
    hwnd.0 as usize as u64
}

/// The window a UI id (see `id`) names.
#[must_use]
pub fn hwnd_of(id: u64) -> HWND {
    HWND(usize::try_from(id).unwrap_or(0) as _)
}

/// Handles the burst of events this one belongs to once it settles.
fn schedule(state: &State) {
    let ms = u32::try_from(SETTLE.as_millis()).unwrap_or(30);
    // SAFETY: (re)starts our own timer on our own window.
    unsafe { SetTimer(Some(state.hwnd), REFRESH_TIMER, ms, None) };
}

/// The window in front, as the taskbar sees it: a dialog counts as its
/// app's window. The dock itself never counts: clicking it keeps the app
/// that was in front marked as active.
fn foreground_window(own_pid: u32) -> Option<u64> {
    // SAFETY: plain query.
    let front = unsafe { ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    (!front.is_invalid() && windows::window_pid(front) != own_pid)
        .then(|| id(windows::root_owner(front)))
}

/// Whether `hwnd` has the keyboard right now. Not `state.foreground`, which
/// skips our own windows: while the dock has the keyboard (its shortcut),
/// the app it shows in front can still flash for attention.
fn really_in_front(hwnd: HWND) -> bool {
    // SAFETY: plain query.
    let front = unsafe { ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    !front.is_invalid() && id(windows::root_owner(front)) == id(windows::root_owner(hwnd))
}

/// A window came to the front. The shell hook names no window when the one
/// activated has no taskbar button, our dock included (a click on it
/// activates it), so then Windows is asked which window it is; without
/// that, a click on the app in front would find nothing in front.
fn set_foreground(state: &mut State, hwnd: HWND) {
    let hwnd = if hwnd.is_invalid() {
        // SAFETY: plain query.
        unsafe { ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }
    } else {
        hwnd
    };
    if hwnd.is_invalid() {
        debug!("apps: nothing in front");
        state.foreground = None;
    } else {
        let root = windows::root_owner(hwnd);
        if windows::window_pid(root) == state.own_pid {
            debug!(window = id(root), "apps: our own window in front, ignored");
            return;
        }
        let front = id(root);
        debug!(window = front, "apps: in front");
        state.foreground = Some(front);
        state.recent.retain(|&other| other != front);
        state.recent.insert(0, front);
        state.attention.remove(&front);
    }
    schedule(state);
}

fn refresh(state: &mut State) {
    let found = windows::taskbar_windows(&mut state.cache, state.own_pid);
    // Keep the order windows first appeared in; new ones go last.
    let mut windows: Vec<OpenWindow> = state
        .windows
        .iter()
        .filter_map(|known| found.iter().find(|window| id(window.hwnd) == known.id))
        .chain(found.iter().rev().filter(|window| {
            !state
                .windows
                .iter()
                .any(|known| known.id == id(window.hwnd))
        }))
        .map(|window| open_window(state, window))
        .collect();
    windows.dedup_by_key(|window| window.id);
    // A minimised window is not in front. Windows says so itself when the
    // window in front is minimised, but not when the dock had the keyboard
    // (its shortcut) and the window shown in front was minimised from it.
    if windows
        .iter()
        .any(|window| Some(window.id) == state.foreground && window.minimized)
    {
        state.foreground = None;
    }
    state
        .attention
        .retain(|attention| windows.iter().any(|window| window.id == *attention));
    state
        .recent
        .retain(|recent| windows.iter().any(|window| window.id == *recent));
    state.windows = windows;
    state.apps = state
        .arranger
        .arrange(&state.pins, &state.windows, state.foreground);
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

fn open_window(state: &State, window: &windows::Found) -> OpenWindow {
    let entry = state.index.find(&window.identity);
    let app_name = entry.map_or_else(
        || {
            window
                .identity
                .exe
                .as_deref()
                .and_then(std::path::Path::file_stem)
                .map_or_else(
                    || window.title.clone(),
                    |stem| stem.to_string_lossy().into_owned(),
                )
        },
        |entry| entry.name.clone(),
    );
    let launch = entry
        .map(|entry| Launch::AppsFolder {
            aumid: entry.app_id.clone(),
        })
        .or_else(|| window.identity.exe.clone().map(|path| Launch::Exe { path }));
    OpenWindow {
        id: id(window.hwnd),
        identity: window.identity.clone(),
        title: window.title.clone(),
        app_name,
        launch,
        minimized: window.minimized,
        attention: state.attention.contains(&id(window.hwnd)),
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
        windows: app
            .windows
            .iter()
            .filter_map(|&wid| state.windows.iter().find(|window| window.id == wid))
            .map(|window| WindowView {
                id: window.id,
                title: window.title.clone(),
                minimized: window.minimized,
            })
            .collect(),
    }
}

fn send_icons(state: &mut State) {
    let mut icons = Vec::new();
    for app in &state.apps {
        if state.icons_sent.contains(&app.key) {
            continue;
        }
        state.icons_sent.insert(app.key.clone());
        let sources = shell::icon_sources(&app.identity, app.launch.as_ref(), &state.index);
        if let Some(png) = shell::icon_png(&sources, state.icon_px) {
            icons.push((app.key.clone(), png));
        } else {
            debug!(app = %app.name, "apps: no icon");
        }
    }
    if !icons.is_empty() {
        (state.listener.icons)(icons);
    }
}

fn handle(state: &mut State, command: Command) {
    match command {
        Command::SetPins(pins) => {
            if pins != state.pins {
                state.pins = pins;
                refresh(state);
            }
        }
        Command::SetIconSize(px) => {
            if px != state.icon_px {
                state.icon_px = px;
                state.icons_sent.clear();
                send_icons(state);
            }
        }
        Command::Click(key) => {
            let Some(app) = state.apps.iter().find(|app| app.key == key) else {
                return;
            };
            let decision = click(app, state.foreground, &state.recent);
            debug!(key, foreground = ?state.foreground, windows = ?app.windows, ?decision, "apps: click");
            match decision {
                Click::Launch => {
                    let now = Instant::now();
                    if state
                        .starting
                        .get(&key)
                        .is_some_and(|starting| starting.pending(now, 0))
                    {
                        debug!(key, "apps: still starting, click ignored");
                        return;
                    }
                    let (launch, identity, name) =
                        (app.launch.clone(), app.identity.clone(), app.name.clone());
                    start(launch, identity, &name);
                    mark_starting(state, key, 0);
                }
                Click::Focus(window) => focus(hwnd_of(window)),
                Click::Minimize(window) => {
                    // SAFETY: plain call on a window handle; async so a hung
                    // app can't block us.
                    let _ = unsafe { ShowWindowAsync(hwnd_of(window), SW_MINIMIZE) };
                }
            }
        }
        Command::Launch(key) => {
            if let Some(app) = state.apps.iter().find(|app| app.key == key) {
                let windows = app.windows.len();
                start(app.launch.clone(), app.identity.clone(), &app.name);
                mark_starting(state, key, windows);
            }
        }
        Command::FocusWindow(window) => focus(hwnd_of(window)),
        Command::CloseWindow(window) => close(window),
        Command::CloseApp(key) => {
            if let Some(app) = state.apps.iter().find(|app| app.key == key) {
                app.windows.iter().copied().for_each(close);
            }
        }
        Command::Pin(key) => pin(state, &key),
        Command::Unpin(key) => {
            let before = state.pins.len();
            state.pins.retain(|pin| pin.identity.key() != key);
            if state.pins.len() != before {
                info!("apps: unpinned an app");
                (state.listener.pins)(state.pins.clone());
                refresh(state);
            }
        }
        Command::OpenRecent(target) => {
            std::thread::spawn(move || {
                com_thread(|| {
                    if let Err(err) = shell::open(&target, None) {
                        warn!(%err, "apps: could not open a recent file");
                    }
                });
            });
        }
        Command::Menu(key, reply) => {
            let _ = reply.send(menu(state, &key));
        }
        Command::Windows(reply) => {
            let _ = reply.send(state.views.clone());
        }
        Command::Start => toggle_start(state),
    }
}

fn pin(state: &mut State, key: &str) {
    let Some(app) = state.apps.iter().find(|app| app.key == key && !app.pinned) else {
        return;
    };
    let Some(launch) = app.launch.clone() else {
        return;
    };
    state.pins.push(PinnedApp {
        name: app.name.clone(),
        identity: app.identity.clone(),
        launch,
    });
    info!("apps: pinned an app");
    (state.listener.pins)(state.pins.clone());
    refresh(state);
}

fn menu(state: &State, key: &str) -> Option<AppMenu> {
    let app = state.apps.iter().find(|app| app.key == key)?;
    let app_id = app.identity.aumid.clone().or_else(|| {
        state
            .index
            .find(&app.identity)
            .map(|entry| entry.app_id.clone())
    });
    let recent = app_id
        .as_deref()
        .map(|app_id| shell::recent_files(app_id, MAX_RECENT))
        .unwrap_or_default();
    debug!(app = %app.name, recent = recent.len(), "apps: menu");
    Some(AppMenu {
        key: app.key.clone(),
        name: app.name.clone(),
        pinned: app.pinned,
        can_pin: !app.pinned && app.launch.is_some(),
        windows: app.windows.len(),
        recent,
    })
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
    refresh(state);
}

/// Starts an app on a short-lived thread: the shell can take a moment.
fn start(launch: Option<Launch>, identity: Identity, name: &str) {
    info!(app = %name, "apps: launching");
    let spawned = std::thread::Builder::new()
        .name("launch".into())
        .spawn(move || {
            com_thread(|| {
                if let Err(err) = shell::launch(launch.as_ref(), &identity) {
                    warn!(%err, "apps: could not launch the app");
                }
            });
        });
    if let Err(err) = spawned {
        warn!(%err, "apps: could not start the launch thread");
    }
}

/// Brings a window to the front, restoring it if minimised. Windows only
/// lets the process that had the last input do this; the click on the dock
/// went to the web view's process, so an empty input event from us comes
/// first (the same way `PowerToys` Run does it).
fn focus(hwnd: HWND) {
    // SAFETY: plain query on a window handle; a stale handle just fails.
    if unsafe { IsIconic(hwnd) }.as_bool() {
        // SAFETY: as above; async so a hung app can't block us.
        let _ = unsafe { ShowWindowAsync(hwnd, SW_RESTORE) };
    }
    let input = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    // SAFETY: one valid INPUT of the size passed.
    unsafe {
        SendInput(
            &[input],
            i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(0),
        )
    };
    // SAFETY: plain call on a window handle.
    if !unsafe { SetForegroundWindow(hwnd) }.as_bool() {
        warn!("apps: Windows did not bring the window to the front");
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
