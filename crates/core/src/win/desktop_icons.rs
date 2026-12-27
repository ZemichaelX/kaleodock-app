//! Where the desktop's icons are, for the texts that lie on their names
//! (KD-462, `kaleo_core::glass::names`).
//!
//! Asked of Windows' shell through its documented folder view
//! (`IShellWindows`, `IFolderView`): the places alone, and nothing is put
//! into Explorer. How much room a name takes is measured here ([`labels`]);
//! the name itself is let go at once. The question is answered by Explorer,
//! which may hang, so it is asked on a thread of its own and waited for
//! [`LIMIT`] at most. No answer is `None`: an icon may be anywhere.
//!
//! Nothing polls. It is asked again when the app says so ([`Icons::ask`])
//! and, by a window event hook on the one thread that draws the icons, a
//! moment after an icon came, went, was moved or renamed, or the icons were
//! shown or hidden. Without an answer it asks again a few times, then waits for the
//! next event.

use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use tracing::{debug, warn};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoUninitialize, IServiceProvider,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    CSIDL_DESKTOP, FOLDERVIEWMODE, FVM_ICON, FWF_NOICONS, IFolderView2, ILFree, IShellBrowser,
    IShellWindows, SID_STopLevelBrowser, SVGIO_ALLVIEW, SWC_DESKTOP, SWFO_NEEDDISPATCH,
    ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE,
    EVENT_OBJECT_REORDER, EVENT_SYSTEM_CAPTUREEND, FindWindowExW, GetMessageW,
    GetWindowThreadProcessId, IsWindowVisible, KillTimer, MSG, OBJID_CARET, OBJID_CURSOR,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_QUIT, WM_TIMER,
};
use windows::core::{Error, HRESULT, Interface, PCWSTR, w};

use super::monitor;
use crate::glass::names::{Cells, Placed};
use labels::Labels;

mod labels;

/// How long an answer is waited for, on this thread alone. Until the first
/// one, or this, nothing is covered.
const LIMIT: Duration = Duration::from_secs(1);
/// A dragged or new icon tells of itself several times; they are one change.
const SETTLE_MS: u32 = 250;
/// Without an answer it is asked again after this, so many times.
const AGAIN_MS: u32 = 3000;
const AGAIN: u8 = 5;
/// The height of a line of a name, in DIP: Segoe UI at 9 pt.
const LINE_DIP: f64 = 16.0;
const ASK: u32 = WM_APP + 0x46;

/// What Windows said. `icons` is `None` where it said nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub icons: Option<Vec<Placed>>,
    pub took: Duration,
}

/// Hears each answer, on this watch's own thread.
pub type Heard = Box<dyn Fn(Said) + Send>;

/// The icons' places, and the thread that drew them.
struct Answer {
    icons: Vec<Placed>,
    /// The window that holds the icons.
    window: isize,
}

/// Which of the calls Windows refused, and how. A code and no more: an
/// [`Error`] may hold an object of the thread that asked.
struct Refused {
    call: &'static str,
    code: HRESULT,
}

fn refused(call: &'static str) -> impl Fn(Error) -> Refused {
    move |err| Refused {
        call,
        code: err.code(),
    }
}

type Asked = Result<Answer, Refused>;

struct State {
    heard: Heard,
    /// The question's own thread, and where its answers arrive.
    asker: Option<(Sender<()>, Receiver<Asked>)>,
    /// A question is still out: Explorer hangs.
    out: bool,
    /// The thread whose events are heard, and the hooks on it.
    followed: u32,
    hooks: Vec<HWINEVENTHOOK>,
    timer: usize,
    again: u8,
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

/// The watch. Dropping it ends its thread.
#[derive(Debug)]
pub struct Icons {
    thread: u32,
}

impl Icons {
    /// Asks where the icons are, and tells `heard` each time it was asked.
    /// `None` when there is no thread for it.
    #[must_use]
    pub fn start(heard: Heard) -> Option<Self> {
        let (ready, started) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("desktop-icons".into())
            .spawn(move || run(heard, &ready));
        if let Err(err) = thread {
            warn!(%err, "desktop icons: no thread, so a name may be behind any text");
            return None;
        }
        let icons = Self {
            thread: started.recv().ok()?,
        };
        icons.ask();
        Some(icons)
    }

    /// Asks again. Returns at once.
    pub fn ask(&self) {
        self.post(ASK);
    }

    fn post(&self, message: u32) {
        // SAFETY: plain values; an id of a thread that ended just fails.
        let _ = unsafe { PostThreadMessageW(self.thread, message, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for Icons {
    fn drop(&mut self) {
        self.post(WM_QUIT);
    }
}

fn run(heard: Heard, ready: &Sender<u32>) {
    let mut msg = MSG::default();
    // SAFETY: gives this thread its message queue, so nothing posted from
    // here on is lost; `msg` is a valid out-pointer.
    let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE) };
    STATE.set(Some(State {
        heard,
        asker: None,
        out: false,
        followed: 0,
        hooks: Vec::new(),
        timer: 0,
        again: 0,
    }));
    // SAFETY: takes no arguments.
    let _ = ready.send(unsafe { GetCurrentThreadId() });
    // SAFETY: a standard message loop on this thread.
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        match msg.message {
            WM_TIMER if msg.hwnd.is_invalid() => with(|state| {
                stop_timer(state);
                look(state);
            }),
            ASK => with(|state| {
                state.again = 0;
                look(state);
            }),
            // SAFETY: `msg` came from GetMessageW. This is what delivers the
            // window events.
            _ => drop(unsafe { DispatchMessageW(&raw const msg) }),
        }
    }
    with(|state| {
        stop_timer(state);
        unhook(state);
    });
    STATE.set(None);
}

fn stop_timer(state: &mut State) {
    let timer = std::mem::take(&mut state.timer);
    if timer != 0 {
        // SAFETY: a thread timer of ours, stopped once.
        let _ = unsafe { KillTimer(None, timer) };
    }
}

/// Looks again in `ms`, however often it is asked for until then.
fn look_in(state: &mut State, ms: u32) {
    if state.timer == 0 {
        // SAFETY: a thread timer (no window, no callback).
        state.timer = unsafe { SetTimer(None, 0, ms, None) };
    }
}

fn look(state: &mut State) {
    let began = Instant::now();
    let answer = answer(state);
    let icons = match answer {
        Some(Ok(answer)) => {
            state.again = 0;
            follow(state, answer.window);
            Some(answer.icons)
        }
        failed => {
            if let Some(Err(Refused { call, code })) = failed {
                debug!(call, err = %code.message(), code = %format_args!("{:#010X}", code.0), "desktop icons: Windows did not say where they are");
            }
            if state.again < AGAIN {
                state.again += 1;
                look_in(state, AGAIN_MS);
            }
            None
        }
    };
    (state.heard)(Said {
        icons,
        took: began.elapsed(),
    });
}

/// Asks on the other thread, and waits [`LIMIT`] at most.
fn answer(state: &mut State) -> Option<Asked> {
    if state.asker.is_none() {
        state.asker = asker();
        state.out = false;
    }
    let (ask, answers) = state.asker.as_ref()?;
    if state.out {
        // The last one is still out. Its late answer is an old one; without
        // it a new question would only wait behind it.
        answers.try_recv().ok()?.ok()?;
        state.out = false;
    }
    ask.send(()).ok()?;
    match answers.recv_timeout(LIMIT) {
        Ok(answer) => Some(answer),
        Err(RecvTimeoutError::Timeout) => {
            warn!("desktop icons: Explorer did not answer in time");
            state.out = true;
            None
        }
        Err(RecvTimeoutError::Disconnected) => {
            state.asker = None;
            None
        }
    }
}

fn asker() -> Option<(Sender<()>, Receiver<Asked>)> {
    let (ask, asked) = mpsc::channel();
    let (answer, answers) = mpsc::channel();
    std::thread::Builder::new()
        .name("desktop-icons-ask".into())
        .spawn(move || {
            for () in asked {
                if answer.send(read()).is_err() {
                    break;
                }
            }
        })
        .inspect_err(|err| warn!(%err, "desktop icons: no thread to ask on"))
        .ok()?;
    Some((ask, answers))
}

/// One question, in an apartment of its own. Single-threaded: the view's
/// `GetWindow` is an input-synchronous call, and Windows refuses those to
/// another program from a multithreaded one (KD-471). Such an apartment has
/// a window that other programs' broadcasts wait for, so it is gone again
/// before this thread waits for the next question.
fn read() -> Asked {
    // SAFETY: matched below, on this thread.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    com.ok().map_err(refused("CoInitializeEx"))?;
    let said = icons();
    // SAFETY: matches the call above; `icons` let go of every COM object.
    unsafe { CoUninitialize() };
    said
}

/// The desktop's own view, as the shell has it registered.
fn view() -> Result<(IFolderView2, HWND), Refused> {
    let desktop = VARIANT::from(CSIDL_DESKTOP.cast_signed());
    let nowhere = VARIANT::default();
    let mut handle = 0;
    // SAFETY: a documented class of the shell's, by its own interface.
    let windows: IShellWindows =
        unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }
            .map_err(refused("ShellWindows"))?;
    // SAFETY: both variants and `handle` outlive the call.
    let found = unsafe {
        windows.FindWindowSW(
            &raw const desktop,
            &raw const nowhere,
            SWC_DESKTOP,
            &raw mut handle,
            SWFO_NEEDDISPATCH,
        )
    }
    .map_err(refused("FindWindowSW"))?;
    let services: IServiceProvider = found.cast().map_err(refused("IServiceProvider"))?;
    // SAFETY: a documented service of the desktop's window.
    let browser: IShellBrowser =
        unsafe { services.QueryService(&SID_STopLevelBrowser) }.map_err(refused("QueryService"))?;
    // SAFETY: plain call on a live interface.
    let view =
        unsafe { browser.QueryActiveShellView() }.map_err(refused("QueryActiveShellView"))?;
    // SAFETY: as above.
    let window = unsafe { view.GetWindow() }.map_err(refused("GetWindow"))?;
    Ok((view.cast().map_err(refused("IFolderView2"))?, window))
}

fn icons() -> Asked {
    let (view, window) = view()?;
    // The list inside the view draws the icons. "Show desktop icons" off
    // hides it.
    // SAFETY: plain query on a window handle; the class name is static.
    let list = unsafe { FindWindowExW(Some(window), None, w!("SysListView32"), PCWSTR::null()) };
    let list = list.unwrap_or(window);
    let none = Answer {
        icons: Vec::new(),
        window: list.0 as isize,
    };
    // SAFETY: plain query on a window handle.
    let shown = unsafe { IsWindowVisible(list) }.as_bool();
    // SAFETY: plain call on a live interface.
    let flags =
        unsafe { view.GetCurrentFolderFlags() }.map_err(refused("GetCurrentFolderFlags"))?;
    if !shown || flags & FWF_NOICONS.0.cast_unsigned() != 0 {
        return Ok(none);
    }
    let mut origin = POINT::default();
    // SAFETY: `origin` is a valid in and out pointer.
    let _ = unsafe { ClientToScreen(list, &raw mut origin) };
    let main = drawn_at();
    let mut grids = vec![Grid::new(&view, list, main)?];
    // SAFETY: plain call on a live interface.
    let count = unsafe { view.ItemCount(SVGIO_ALLVIEW) }.map_err(refused("ItemCount"))?;
    let mut icons = Vec::new();
    for nth in 0..count {
        // One that went meanwhile is left out: an event tells of it.
        // SAFETY: plain call; the item is freed below.
        let Ok(item) = (unsafe { view.Item(nth) }) else {
            continue;
        };
        // SAFETY: `item` is the list the call above handed out.
        let at = unsafe { view.GetItemPosition(item) };
        if let Ok(at) = at {
            let (left, top) = (origin.x + at.x, origin.y + at.y);
            let here = monitor::scale_at(left, top);
            if !grids.iter().any(|grid| grid.is_for(here)) {
                // Refused, that of the main screen has to do.
                grids.extend(Grid::new(&view, list, here));
            }
            // Another screen with a scale of its own: Windows doesn't say in
            // which of the two it draws there, so the room is that of both.
            let each = grids
                .iter()
                .filter(|grid| grid.is_for(main) || grid.is_for(here))
                .map(|grid| grid.placed(left, top, item));
            icons.extend(each.reduce(Placed::with));
        }
        // SAFETY: ours to free, once.
        unsafe { ILFree(Some(item)) };
    }
    Ok(Answer { icons, ..none })
}

/// The scale Windows draws the icons at: its main screen's, as it is now. The
/// list's own window goes on saying the one Explorer started with after the
/// scale was changed, so a name's second line was left out (KD-591).
fn drawn_at() -> f64 {
    f64::from(monitor::primary_dpi()) / 96.0
}

/// How the icons are laid out where they are drawn at `scale`.
struct Grid {
    scale: f64,
    cells: Cells,
    labels: Option<Labels>,
}

impl Grid {
    fn new(view: &IFolderView2, list: HWND, scale: f64) -> Result<Self, Refused> {
        let (cells, under) = cells(view, scale, scale / monitor::scale_for(list))?;
        let labels = under.then(|| Labels::new(scale, &cells)).flatten();
        Ok(Self {
            scale,
            cells,
            labels,
        })
    }

    fn is_for(&self, scale: f64) -> bool {
        (self.scale - scale).abs() < 0.01
    }

    fn placed(&self, left: i32, top: i32, item: *const ITEMIDLIST) -> Placed {
        let label = self.labels.as_ref().and_then(|labels| labels.of(item));
        self.cells.placed(left, top, label)
    }
}

/// The grid, and whether the names are under the pictures: some programs set
/// the desktop to a list. Drawn at `scale`, which is `times` as large as the
/// list window's own: it says its grid in that one, 76 for icons 95 apart.
fn cells(view: &IFolderView2, scale: f64, times: f64) -> Result<(Cells, bool), Refused> {
    let mut spacing = POINT::default();
    // SAFETY: `spacing` is a valid out-pointer.
    unsafe { view.GetSpacing(&raw mut spacing) }.map_err(refused("GetSpacing"))?;
    let (mut mode, mut icon) = (FOLDERVIEWMODE::default(), 0);
    // SAFETY: both are valid out-pointers.
    unsafe { view.GetViewModeAndIconSize(&raw mut mode, &raw mut icon) }
        .map_err(refused("GetViewModeAndIconSize"))?;
    let drawn = |length: i32| crate::appbar::to_px(f64::from(length), times);
    let cells = Cells {
        spacing: (drawn(spacing.x), drawn(spacing.y)),
        icon: (icon, crate::appbar::to_px(f64::from(icon), scale)),
        line: crate::appbar::to_px(LINE_DIP, scale),
    };
    Ok((cells, mode == FVM_ICON))
}

/// Hears of the icons from the thread that draws them.
fn follow(state: &mut State, window: isize) {
    let hwnd = HWND(window as *mut core::ffi::c_void);
    // SAFETY: plain query on a window handle; a stale one reads 0.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
    if state.followed == thread {
        return;
    }
    unhook(state);
    // 0 would hear every program.
    if thread == 0 {
        return;
    }
    state.followed = thread;
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    state.hooks = [
        // Made, gone, shown, hidden, in another order.
        (EVENT_OBJECT_CREATE, EVENT_OBJECT_REORDER),
        // Moved, renamed: another name takes another room.
        (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE),
        // The end of a drag.
        (EVENT_SYSTEM_CAPTUREEND, EVENT_SYSTEM_CAPTUREEND),
    ]
    .into_iter()
    .filter_map(|(min, max)| {
        // SAFETY: `on_event` matches WINEVENTPROC and lives for the program;
        // out-of-context hooks need no DLL and call back on this thread.
        let hook = unsafe { SetWinEventHook(min, max, None, Some(on_event), 0, thread, flags) };
        (!hook.is_invalid()).then_some(hook)
    })
    .collect();
}

fn unhook(state: &mut State) {
    state.followed = 0;
    for hook in state.hooks.drain(..) {
        // SAFETY: each came from SetWinEventHook on this thread and is
        // removed once.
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
    // The pointer and the caret move all the time.
    if object == OBJID_CURSOR.0 || object == OBJID_CARET.0 {
        return;
    }
    with(|state| look_in(state, SETTLE_MS));
}
