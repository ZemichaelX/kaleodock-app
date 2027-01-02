//! The dock window and its place on screen.
//!
//! `DockController` lives on the UI thread (window handles are not
//! thread-safe) and reacts to shell events: it claims the AppBar band, keeps
//! the taskbar hidden, steps aside for full-screen apps and recovers after an
//! Explorer restart. It also owns the shadow window and applies dock
//! settings edited while the app runs.
//!
//! At start the dock takes over in this order, so the bottom of the screen
//! is never empty, however long the web view takes to load its page (seconds
//! on a fresh profile):
//!
//! 1. The watchdog is running. The dock is placed where it will stay, as if
//!    the taskbar were already gone, and shown over the taskbar.
//! 2. The UI draws a frame while the window is on screen
//!    ([`frame_drawn`]).
//! 3. Only then is the taskbar hidden and the AppBar band claimed. Both
//!    give the same place, so the dock doesn't move.
//!
//! If the page never draws, the taskbar is never hidden.
//!
//! With "Hide the dock automatically" on, the dock reserves no space and
//! slides off the screen edge when the pointer leaves it
//! ([`kaleo_core::autohide`] decides when). Hidden, its window keeps only a
//! clear strip along the edge, which hears the pointer arrive.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, TryLockError};
use std::time::{Duration, Instant};

use kaleo_core::appbar::{
    DockLayout, DockSize, Edge, Rect, RoomStep, RoomWatch, area_beside, below_eleven, keeps_clear,
    moved_away, to_px,
};
use kaleo_core::autohide::{Action, AutoHide, Event, STRIP_PX, Timer, edge_strip};
use kaleo_core::cover::{FullscreenHeard, FullscreenStep, FullscreenWatch, Guard, LookOut};
use kaleo_core::glass::beside::Shown;
use kaleo_core::glass::made::Made;
use kaleo_core::keep_awake::screen_on_is_a_wake;
use kaleo_core::on_top::{Dock, Mend, OnTop};
use kaleo_core::recycle::Change;
use kaleo_core::settings::{DockHide, DockSettings};
use kaleo_core::shadow::ShadowSpec;
use kaleo_core::taskbar::{ShowRate, TaskbarState};
use kaleo_core::win::appbar::AppBar;
use kaleo_core::win::backdrop;
use kaleo_core::win::cover::{self, Fullscreen};
use kaleo_core::win::edge_pointer::EdgePointer;
use kaleo_core::win::in_the_way::InTheWay;
use kaleo_core::win::monitor::{self, primary_monitor};
use kaleo_core::win::rehide::{self, RehideHook};
use kaleo_core::win::shadow::ShadowWindow;
use kaleo_core::win::shell_window::{self, APPBAR_CALLBACK, ShellEvent};
use kaleo_core::win::{shell_calls, startup, theme, watch, watchdog};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Runtime, WebviewWindow};
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::app::{SharedTaskbar, Taskbar, lock};
use crate::ipc::{DockPlacement, publish_placement};

pub const LABEL: &str = crate::DOCK_LABEL;

/// Two AppBars that keep moving each other could loop forever. Past this
/// many placements in one window we stop reacting to the shell's "position
/// changed" until the window passes, so a fight can't burn CPU.
const MAX_PLACEMENTS: u32 = 30;
/// Room for magnified icons beyond the glass, in DIPs on the M dock
/// (scaled with the dock size). The window always has it; of it, only what
/// the page draws there (magnified icons) shows and takes the pointer.
const HOVER_ROOM_DIP: f64 = 16.0;
const PLACEMENT_WINDOW: Duration = Duration::from_secs(10);

/// Magnified icons whose places have stayed as they are for this long are
/// drawn there: the page says each step of the way.
const ICONS_REST: Duration = Duration::from_millis(150);
/// If the UI never says its gap animation ended (a hung web view), the dock
/// window is shrunk back to its final size anyway after this long. The
/// animation itself is 240 ms.
const MOVE_TIMEOUT: Duration = Duration::from_millis(1500);
/// How long the work area has to stay the same before the widgets move to
/// it. Windows changes it in steps (the taskbar's room, then the dock's
/// band), and a widget moved for a step in between would stay moved.
const AREA_SETTLE: Duration = Duration::from_millis(500);

/// If the UI never says its auto-hide slide ended, the dock goes on as if
/// it had after this long. The springs settle in under 400 ms.
const SLIDE_TIMEOUT: Duration = Duration::from_secs(1);
/// From the start of a slide in until the glass is within a pixel or two of
/// its place: it takes 240 ms and most of the way at once.
const ALL_BUT_IN: Duration = Duration::from_millis(170);
/// The blur behind the glass comes in over so long.
const BLUR_IN_MS: u32 = 140;

/// Why the dock takes its place as it slides in: the user asked for it, so
/// it does even while it rests ([`OnTop`]).
const COMES_IN: &str = "the dock comes in";

/// Tauri's default WebView2 switches, which we keep.
/// Chromium features we turn off in every web view: Edge's out-of-process
/// UI and PDF viewer, and `SmartScreen` (we load only our own pages).
/// Chromium reads only the last `--disable-features`, so every one goes in
/// this list.
const DISABLED_FEATURES: &[&str] = &["msWebOOUI", "msPdfOOUI", "msSmartScreenProtection"];

/// Chromium features we turn on in every web view: the network service runs
/// in the browser process, not a process of its own. Measured on CI at
/// Normal memory: one process and about 3.5 MB fewer. Our pages load only
/// local files.
const ENABLED_FEATURES: &[&str] = &["NetworkServiceInProcess2"];

/// Every Kaleo surface shares one renderer process. The limit alone left the
/// dock's page and the popups' page in a renderer each (WebView2's own
/// process list, CI); `--process-per-site` puts every page of our one site
/// in one. Measured on CI over 20 minutes in use, the whole process tree's
/// private memory: 161 to 164 MB with the limit alone, 128 to 130 MB with
/// both (7 processes, not 8). The trade-off: a renderer crash takes every
/// surface down at once, so they are reloaded together.
pub const SHARED_RENDERER: &[&str] = &[RENDERER_LIMIT, "--process-per-site"];

/// At most one renderer process (a soft limit, see [`SHARED_RENDERER`]).
pub const RENDERER_LIMIT: &str = "--renderer-process-limit=1";

/// WebView2 options on top of the shipped ones (the bench build measures
/// each).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct BrowserExtras {
    /// Chromium features to disable, merged into the one list.
    pub off: Vec<String>,
    /// Chromium features to enable.
    pub on: Vec<String>,
    /// Command line switches.
    pub switches: Vec<String>,
}

/// The WebView2 command line, the same for every web view (they share one
/// browser process, which takes one set of options).
pub fn browser_args() -> String {
    #[cfg(feature = "bench")]
    let (extra, shared) = (
        crate::bench::browser_extras(),
        crate::bench::shared_renderer(),
    );
    #[cfg(not(feature = "bench"))]
    let (extra, shared) = (BrowserExtras::default(), SHARED_RENDERER);
    compose_args(extra, shared)
}

/// The command line from the shipped options, `extra` on top, and the
/// `shared` renderer switches.
fn compose_args(extra: BrowserExtras, shared: &[&str]) -> String {
    let off = DISABLED_FEATURES
        .iter()
        .map(|&feature| feature.to_owned())
        .chain(extra.off);
    let on = ENABLED_FEATURES
        .iter()
        .map(|&feature| feature.to_owned())
        .chain(extra.on);
    let mut args = format!(
        "--disable-features={} --enable-features={}",
        off.collect::<Vec<_>>().join(","),
        on.collect::<Vec<_>>().join(",")
    );
    let shared = shared.iter().map(|&switch| switch.to_owned());
    for switch in extra.switches.into_iter().chain(shared) {
        args.push(' ');
        args.push_str(&switch);
    }
    args
}

/// Every Kaleo web view shares one WebView2 profile in our data folder, so
/// they share one browser process and uninstall removes one folder.
/// How long after a web view that was not made the one more try comes.
const WEB_VIEW_RETRY: Duration = Duration::from_secs(1);

pub fn webview_data_dir() -> PathBuf {
    taskbar_guard::paths::data_dir().join("WebView2")
}

/// Whether a web view of ours has run on this PC since the install: the
/// browser's own state is in its profile.
pub fn webview_ran_before() -> bool {
    webview_data_dir()
        .join("EBWebView")
        .join("Local State")
        .exists()
}

/// `KALEO_BLUR=off`: for screenshots on a PC without a graphics card,
/// where Windows draws the blur black (CI). The glass is kept, without
/// Windows' blur behind the popups: over one flat colour a blur changes
/// nothing, so a popup shot there over a flat window is what a PC shows.
/// Without it such a PC gets solid surfaces (`solid`, KD-071).
pub fn blur_off_asked() -> bool {
    std::env::var_os("KALEO_BLUR").is_some_and(|value| value.eq_ignore_ascii_case("off"))
}

/// Windows' blur behind a popup's window (`hwnd`, ours), or none with
/// [`blur_off_asked`]. Returns `false` where Windows refused.
pub fn popup_blur(hwnd: HWND) -> bool {
    if blur_off_asked() {
        return kaleo_core::win::popup::no_blur(hwnd);
    }
    kaleo_core::win::popup::blur_behind(hwnd)
}

/// Where everything is, in physical pixels, once placed.
#[derive(Debug, Clone, Copy)]
struct Placed {
    layout: DockLayout,
    scale: f64,
    monitor: Rect,
    window: Rect,
    glass: Rect,
}

/// Where the dock is, for windows placed beside it (the previews).
#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    pub edge: Edge,
    pub scale: f64,
    pub monitor: Rect,
    /// The dock window right now (the web view's origin). It includes the
    /// room for magnified icons, which is mostly clear: measure the dock by
    /// `glass`, and ask `takes_pointer` what is under the pointer.
    pub window: Rect,
    /// The glass itself: what a menu, the previews or the tooltip opened
    /// from the dock sit a flyout gap from.
    pub glass: Rect,
}

/// Logs Windows' own full-screen answer at a notice and 50, 250 and
/// 1000 ms after it: whether it only comes late, or never (KD-211).
fn note_shell_answers() {
    let _ = std::thread::Builder::new()
        .name("fullscreen answers".into())
        .spawn(|| {
            let mut slept = 0;
            for after_ms in [0u64, 50, 250, 1000] {
                std::thread::sleep(Duration::from_millis(after_ms - slept));
                slept = after_ms;
                info!(
                    after_ms,
                    state = cover::shell_state(),
                    fills_the_screen = cover::fillers_for_the_log(),
                    "dock: Windows' own full-screen answer"
                );
            }
        });
}

/// The fault put back, for CI (`on-top-once`): the dock asks for its place
/// on top and never looks whether it has it, as before KD-405.
#[cfg(feature = "bench")]
fn on_top_once() -> bool {
    crate::bench::on_top_once()
}
#[cfg(not(feature = "bench"))]
const fn on_top_once() -> bool {
    false
}

struct DockController {
    app: AppHandle,
    window: WebviewWindow,
    hwnd: HWND,
    taskbar: SharedTaskbar,
    appbar: Option<AppBar>,
    rehide: Option<RehideHook>,
    shadow: Option<ShadowWindow>,
    edge: Edge,
    settings: DockSettings,
    placed: Option<Placed>,
    /// The work area the widgets and the Island were last given.
    area: Option<Rect>,
    /// Counts the looks at the work area asked for: only the last one runs.
    area_looks: u64,
    /// The dock's own room in it, which Windows may give away (KD-633).
    room: RoomWatch,
    /// The same limits for a window that somebody else moved, below Windows 11
    /// (KD-638).
    window_back: RoomWatch,
    /// A gap change being animated: the window spans the old and new
    /// places until the UI says the glass has arrived.
    moving: Option<(u64, Placed)>,
    move_count: u64,
    arrival: Arrival,
    /// Set while the dock first appears: its shadow is drawn right after,
    /// so rendering it doesn't delay the dock.
    shadow_deferred: bool,
    fullscreen: bool,
    /// How often the dock took its place on top back lately (KD-405).
    on_top: OnTop,
    /// When it looks again how it stands, if that is on its way (KD-425).
    on_top_due: Option<Instant>,
    /// When the screen went off, if it is off (KD-224).
    display_off_at: Option<Instant>,
    /// What the dock still looks for after a full-screen notice (KD-211).
    fullscreen_watch: FullscreenWatch,
    /// Why it guards, as the last look had it.
    fullscreen_guard: Guard,
    /// Looks posted and not yet heard: at most one at a time.
    fullscreen_looks_out: u8,
    /// The dock page is loading again after a page process recycle: the
    /// shadow stays hidden until the page reports a frame drawn, so the
    /// dock never shows a shadow without its glass.
    reloading: bool,
    /// When the taskbar's hide at start was sent to Explorer, until it has
    /// finished: its start-up mark waits for it.
    hide_sent: Option<Instant>,
    placements: u32,
    placement_window_start: Instant,
    /// Until then the dock's own change is settling: the shell's "position
    /// changed" that answer it aren't counted against a fight.
    placements_settle_until: Option<Instant>,
    raised: Raised,
    /// The clip last given to the window, so an unchanged shape isn't set
    /// again.
    clipped: Option<Clip>,
    /// "Hide the dock automatically": whether the dock is away now.
    autohide: AutoHide,
    /// The watch for a window over the dock, while the choice is "When a
    /// window is in the way" and the dock has taken over.
    in_the_way: Option<InTheWay>,
    /// Windows' own word on the pointer at the edge, from the first hide on
    /// (KD-473).
    edge_pointer: Option<EdgePointer>,
    /// The glass sliding out or back in, until the UI says it has arrived.
    slide: Slide,
    slide_count: u64,
    /// The slide in, by token, whose glass is all but there: the blur
    /// behind it may come (KD-661).
    all_but_in: Option<u64>,
    /// A change of screen edge under way.
    edge_change: Option<EdgeChange>,
    /// What held the dock on screen at the last hide check, so each hold
    /// is logged once.
    holding: Option<&'static str>,
}

/// The auto-hide slide under way, by token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slide {
    Still,
    /// Out past the screen edge: the window keeps its clip until the glass
    /// is gone, then only the strip at the edge.
    Out(u64),
    /// Back in: the shadow returns once the glass is there.
    In(u64),
}

/// How far the dock has come in taking the taskbar's place (the module
/// doc's three steps).
/// Which band the dock is placed by: asked of Explorer again (its answer
/// comes later, [`ShellEvent::BandAnswered`]), or the one it has granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Band {
    Ask,
    Granted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrival {
    /// Not shown: the watchdog isn't up yet.
    Hidden,
    /// Shown over the taskbar, the watchdog up (`running` or not). `frames`:
    /// the UI's reports since. One isn't enough, as the frame it counted
    /// may have begun before the window was shown ([`frame_drawn`]).
    Shown { running: bool, frames: u8 },
    /// Drawn on screen: the taskbar is hidden and the band ours.
    TookOver,
}

/// Esc is held for a drag in progress (main thread only).
static ESCAPE_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The parts of the dock window that show and take the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Clip {
    /// All of it.
    Whole,
    /// These, in the window's own pixels.
    Parts(Vec<Rect>),
    /// Nothing that shows: one clear pixel, so the page still paints.
    Veil,
}

/// The dock going to another screen edge ("Position" in Settings), in the
/// order it goes. The page slides the glass on the dock's 240 ms curve
/// while `DockPlacement.changing` is true (Figma "Dock - placement").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EdgeChange {
    /// The glass slides off past the old edge, toward this one.
    Leaving(Edge),
    /// The window is at the new edge, showing nothing, until the page has
    /// drawn the glass away past that edge and said so, or this timeout
    /// token runs out.
    Moved(u64),
    /// The glass slides in from the new edge.
    Arriving,
}

/// What the page draws beyond the glass, into the room for magnified
/// icons. The window is clipped to the glass's band and these, so the rest
/// of the room never takes the pointer: a click just above the icons
/// reaches the window behind, as on the taskbar. The window itself never
/// changes for hover: a resize let Windows show one frame of the old
/// picture in the new place (the dock a room's height too high).
#[derive(Debug, Default)]
struct Raised {
    /// A drag lifts what it carries into the room: all of the window takes
    /// the pointer, which the drag holds anyway.
    lifted: bool,
    /// The magnified icons, in the window's own physical pixels, a little
    /// ahead of how they are drawn (where they are growing to).
    icons: Vec<Rect>,
    /// When they last changed.
    moved: Option<Instant>,
}

impl Raised {
    /// The icons grow, or go back, and are drawn a little elsewhere than
    /// `icons` says.
    fn on_the_way(&self) -> bool {
        self.moved.is_some_and(|moved| moved.elapsed() < ICONS_REST)
    }
}

thread_local! {
    static DOCK: RefCell<Option<DockController>> = const { RefCell::new(None) };
    /// The look for a full-screen app that is on its way
    /// ([`DockController::fullscreen_look`]). Kept beside the controller,
    /// not in it: a look that comes back while the controller is busy has
    /// to be freed all the same (KD-353).
    static LOOK_OUT: Cell<LookOut> = const { Cell::new(LookOut::No) };
    /// Why the dock asked whether an app has the screen, where the answer
    /// came back while the controller was busy and was lost: the dock
    /// asks once more, for the same reason ([`fullscreen_ask_back`]).
    static ASK_LOST: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// Whether an app has `monitor` now, by Windows' word or the dock's own
/// look. Windows' word waits on Explorer: keep it off the UI thread where
/// it can be.
fn fullscreen_seen_on(monitor: Option<Rect>) -> Fullscreen {
    monitor.map_or_else(cover::fullscreen_anywhere, cover::fullscreen_on)
}

/// A look for a full-screen app came back with `seen`. UI thread.
///
/// The look is freed whether or not the controller can take its answer.
/// Where it cannot (it is busy, inside a call that pumps messages), the
/// answer is lost and the dock is told to look once more, which reaches
/// it as soon as it is free.
fn fullscreen_look_back(seen: Fullscreen) {
    let handed = DOCK.with(|cell| {
        cell.try_borrow_mut().is_ok_and(|mut dock| {
            if let Some(dock) = dock.as_mut() {
                dock.fullscreen_looked(seen);
            } else {
                LOOK_OUT.set(LookOut::No);
            }
            true
        })
    });
    if !handed {
        let (out, _) = LOOK_OUT.get().came_back(false);
        LOOK_OUT.set(out);
        warn!(
            "dock: a look for a full-screen app came back while the dock was busy; it looks again"
        );
        shell_window::tell(ShellEvent::FullscreenLookAgain);
    }
}

/// The answer to an ask whether an app has the screen came back with
/// `seen`. UI thread.
///
/// Where the controller cannot take it (it is busy), the answer is lost
/// and the dock is told to ask once more, which reaches it as soon as it
/// is free. An ask at a start that went missing left a dock that started
/// under a clear overlay without its guard (KD-346), and one that started
/// over a game on top of it.
fn fullscreen_ask_back(why: &'static str, seen: Fullscreen) {
    let handed = DOCK.with(|cell| {
        cell.try_borrow_mut().is_ok_and(|mut dock| {
            if let Some(dock) = dock.as_mut() {
                dock.fullscreen_answered(why, seen);
            }
            true
        })
    });
    if !handed {
        warn!(
            why,
            "dock: the answer whether an app has the whole screen came back while the dock was busy; it asks again"
        );
        ASK_LOST.set(Some(why));
        shell_window::tell(ShellEvent::FullscreenAsk);
    }
}

/// Runs `f` on the dock controller, if it exists and isn't busy.
fn with_dock(f: impl FnOnce(&mut DockController)) {
    DOCK.with(|cell| {
        if let Ok(mut dock) = cell.try_borrow_mut() {
            if let Some(dock) = dock.as_mut() {
                f(dock);
            }
        } else {
            warn!("dock controller busy; event skipped");
        }
    });
}

/// The page says the pointer entered (`true`) or left the dock.
pub fn pointer<R: Runtime>(app: &AppHandle<R>, on: bool) {
    let event = if on {
        Event::PointerEntered
    } else {
        Event::PointerLeft
    };
    let _ = app.run_on_main_thread(move || {
        with_dock(|dock| {
            #[cfg(feature = "bench")]
            if on && dock.autohide.hidden() && crate::bench::edge_unheard() {
                return;
            }
            dock.auto_hide(event);
        });
    });
}

/// The UI finished sliding the glass out (`hidden`) or back in.
pub fn slid<R: Runtime>(app: &AppHandle<R>, hidden: bool) {
    let _ = app.run_on_main_thread(move || with_dock(|dock| dock.end_slide(hidden, None)));
}

/// The dock's shortcut was pressed: a hidden dock comes back. Main thread.
pub fn shortcut() {
    with_dock(|dock| dock.auto_hide(Event::Shortcut));
}

/// When the dock hides itself. Main thread.
pub fn hide_mode() -> DockHide {
    let mut hide = DockHide::Never;
    with_dock(|dock| hide = dock.settings.hide);
    hide
}

/// What "Hide the dock automatically" in the dock's menu sets when clicked:
/// Never if the dock hides now, by either choice, else the user's last
/// choice (KD-068). Main thread.
pub fn toggled_hide() -> DockHide {
    let mut hide = DockHide::Always;
    with_dock(|dock| hide = dock.toggled_hide());
    hide
}

/// "Hide the dock automatically" from the dock's menu: applied at once and
/// saved to settings.json, keeping everything else in it.
pub fn save_hide(app: &AppHandle, hide: DockHide) {
    let _ = app.run_on_main_thread(move || {
        with_dock(|dock| {
            let mut settings = dock.settings;
            settings.set_hide(hide);
            dock.apply_settings(settings);
        });
    });
    crate::settings_write::change("dock: hide", move |settings| {
        settings.dock.set_hide(hide);
    });
}

/// Where the dock is now. Main thread only (the controller lives there).
pub fn geometry() -> Option<Geometry> {
    let mut geometry = None;
    with_dock(|dock| {
        geometry = dock.placed.map(|placed| Geometry {
            edge: dock.edge,
            scale: placed.scale,
            monitor: placed.monitor,
            window: dock.window_for(&placed),
            glass: placed.glass,
        });
    });
    geometry
}

/// The pointer is over the dock's window now. Main thread only.
pub fn pointer_on_it() -> bool {
    let (x, y) = kaleo_core::win::popup::pointer();
    geometry().is_some_and(|dock| {
        let on = dock.window;
        x >= on.left && x < on.right && y >= on.top && y < on.bottom
    })
}

/// The dock's window. Main thread only.
pub fn hwnd() -> Option<HWND> {
    let mut hwnd = None;
    with_dock(|dock| hwnd = Some(dock.hwnd));
    hwnd
}

/// A drag of an app began (`true`) or ended: Esc cancels it meanwhile.
pub fn dragging<R: Runtime>(app: &AppHandle<R>, on: bool) {
    DRAGGING.store(on, std::sync::atomic::Ordering::SeqCst);
    let _ = app.run_on_main_thread(move || with_dock(|dock| dock.catch_escape(on)));
}

/// Holds Esc (`on`) for the Windows taskbar tile, while Enter on it has the
/// taskbar up with the keyboard in it, or gives it back. Never while an
/// app is dragged: that Esc is the drag's. Main thread only.
pub fn tile_escape(on: bool) {
    if !dragging_now() {
        with_dock(|dock| dock.catch_escape(on));
    }
}

/// An app is being dragged now.
static DRAGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// An app is being dragged now: the page process is not recycled.
pub fn dragging_now() -> bool {
    DRAGGING.load(std::sync::atomic::Ordering::SeqCst)
}

/// The dock page left for a blank page (a page process recycle,
/// `recycle.rs`): the shadow hides until the page reports a frame drawn
/// again ([`frame_drawn`]). Main thread only.
pub fn pages_reloading() {
    with_dock(|dock| {
        dock.reloading = true;
        dock.show_shadow();
    });
}

/// The dock as it stands on the screen, its glass as `made`: what a
/// read of the window behind it leaves out (`crate::dock_behind`). `None`
/// while it moves or carries something. Main thread only.
pub fn shown(made: Made) -> Option<(Shown, Rect)> {
    let mut shown = None;
    with_dock(|dock| shown = dock.shown(made));
    shown
}

/// The dock is on the screen with its page drawn, and no app has the whole
/// screen. Main thread only.
pub fn in_sight() -> bool {
    let mut seen = false;
    with_dock(|dock| seen = dock.in_sight());
    seen
}

/// The tone changed (on the main thread): the shadow follows it.
pub fn tone_changed() {
    with_dock(DockController::redraw_shadow);
}

/// What the blur behind the glass goes by has changed: whether a window is
/// behind the dock, or whether everything is solid. On the main thread, and
/// not within the dock's own work.
pub fn blur_changed(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app.run_on_main_thread(|| with_dock(|dock| dock.show_blur()));
    });
}

/// The page drew something beyond the glass: magnified `icons` (in the
/// window's physical pixels), or a lifted drag.
pub fn set_raised<R: Runtime>(app: &AppHandle<R>, lifted: bool, icons: Vec<Rect>) {
    let _ = app.run_on_main_thread(move || {
        with_dock(|dock| {
            if crate::glass::once_icons_are_back(dock.raised.icons.len(), icons.len()) {
                crate::dock_behind::look_again(&dock.app);
            }
            dock.raised = Raised {
                lifted,
                icons,
                moved: Some(Instant::now()),
            };
            dock.apply_reach();
        });
    });
}

/// Whether the dock window takes the pointer at the screen point `x`, `y`
/// (physical pixels): on the glass's band or a magnified icon, not the clear
/// room above them. Main thread only.
pub fn takes_pointer(x: i32, y: i32) -> bool {
    let mut takes = false;
    with_dock(|dock| takes = dock.takes_pointer_at(x, y));
    takes
}

/// The UI finished animating the glass to its new place.
pub fn settled<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.run_on_main_thread(|| with_dock(|dock| dock.settle(None)));
}

/// The UI drew a frame (two animation frames passed). Returns whether the
/// dock now counts as drawn on screen: the window was shown before the UI
/// began the frame. `false` asks the UI to draw another and report again.
///
/// The UI can't tell whether its window is on screen, and the frame it
/// reports was begun before the report. So the dock counts the second
/// report that arrives while the window is shown: the UI began that frame
/// after the first one came back, which was after the window was shown.
/// Main thread only.
pub fn frame_drawn() -> bool {
    let mut drawn = false;
    with_dock(|dock| drawn = dock.on_frame_drawn());
    if drawn {
        // The dock is in sight with its page drawn: its windows are the
        // ones a file will be dragged over.
        crate::drag_hold::look_again();
    }
    drawn
}

/// Makes the dock's window and its web view. Windows sometimes refuses a
/// web view the first time (0x80080005, "Server execution failed", while
/// another copy's is still shutting down): one more try after a second,
/// and then the answer stands. The caller ends Kaleo without a crash if
/// there is no dock.
fn build_window(app: &AppHandle, page: &str) -> tauri::Result<(WebviewWindow, HWND)> {
    kaleo_core::attempt::twice(
        || {
            crate::surfaces::build(
                crate::surfaces::builder(app, LABEL, page, "Kaleo Dock").on_page_load(
                    |window, payload| {
                        startup::mark(match payload.event() {
                            PageLoadEvent::Started => "page_started",
                            PageLoadEvent::Finished => "page_loaded",
                        });
                        // A page that starts loading takes with it what
                        // the old one said about where a file is taken; a
                        // loaded page can have new windows under the dock's
                        // (also after a recycle).
                        let _ = tauri::Manager::app_handle(&window).run_on_main_thread(
                            match payload.event() {
                                PageLoadEvent::Started => crate::drag_hold::page_started,
                                PageLoadEvent::Finished => crate::drag_hold::look_again,
                            },
                        );
                    },
                ),
            )
        },
        |err| {
            warn!(%err, "dock: its web view was not made; trying once more in a second");
            // A window the first try left behind would keep the label.
            if let Some(left) = tauri::Manager::get_webview_window(app, LABEL)
                && let Err(err) = left.destroy()
            {
                warn!(%err, "dock: the window of the first try was not taken away");
            }
            // A browser started early with other options refuses this one
            // (`preload`): it goes, and the next try starts its own.
            if crate::preload::let_go_and_wait().is_none() {
                std::thread::sleep(WEB_VIEW_RETRY);
            }
        },
    )
}

/// Creates the dock window (hidden) and supervises the watchdog, which
/// `app::run` began launching earlier. The dock is shown once the watchdog
/// is running, and the taskbar hidden only once the dock has drawn.
pub fn start(
    app: &AppHandle,
    taskbar: SharedTaskbar,
    settings: DockSettings,
    watchdog: Option<watchdog::Starting>,
) -> tauri::Result<()> {
    #[cfg(feature = "bench")]
    let bench_page = crate::bench::dock_page();
    #[cfg(feature = "bench")]
    let page = bench_page.as_str();
    #[cfg(not(feature = "bench"))]
    let page = "index.html";
    let (window, hwnd) = build_window(app, page)?;
    startup::mark("dock_window_created");
    crate::drag_hold::take_drops(app, &window, hwnd);
    DOCK.set(Some(DockController {
        app: app.clone(),
        window,
        hwnd,
        taskbar,
        appbar: None,
        rehide: None,
        shadow: create_shadow(),
        edge: settings.edge,
        settings,
        placed: None,
        area: None,
        area_looks: 0,
        room: RoomWatch::default(),
        window_back: RoomWatch::default(),
        moving: None,
        move_count: 0,
        arrival: Arrival::Hidden,
        shadow_deferred: false,
        fullscreen: false,
        on_top: OnTop::default(),
        on_top_due: None,
        display_off_at: None,
        fullscreen_watch: FullscreenWatch::Off,
        fullscreen_guard: Guard::No,
        fullscreen_looks_out: 0,
        reloading: false,
        hide_sent: None,
        placements: 0,
        placement_window_start: Instant::now(),
        placements_settle_until: None,
        raised: Raised::default(),
        clipped: None,
        autohide: AutoHide::new(settings.hide),
        in_the_way: None,
        edge_pointer: None,
        slide: Slide::Still,
        edge_change: None,
        slide_count: 0,
        all_but_in: None,
        holding: None,
    }));
    hear_shell(app, hwnd)?;
    crate::recycle::start(app);

    #[cfg(feature = "bench")]
    crate::bench::start(app);

    watch_settings(app.clone())?;

    let Some(watchdog) = watchdog else {
        let _ = app.run_on_main_thread(|| with_dock(|dock| dock.on_watchdog_ready(false)));
        return Ok(());
    };
    // The Explorer thread ending is handled as a lost watchdog: nothing
    // may stay hidden without it.
    let lost = app.clone();
    shell_calls::on_lost(move || {
        let _ = lost.run_on_main_thread(|| with_dock(DockController::on_watchdog_lost));
    });
    let handle = app.clone();
    std::thread::Builder::new()
        .name("watchdog".into())
        .spawn(move || {
            let ready = handle.clone();
            watchdog.supervise(
                move |running| {
                    let _ = ready.run_on_main_thread(move || {
                        with_dock(|dock| dock.on_watchdog_ready(running));
                    });
                },
                move || {
                    let _ =
                        handle.run_on_main_thread(|| with_dock(DockController::on_watchdog_lost));
                },
            );
        })?;
    Ok(())
}

fn create_shadow() -> Option<ShadowWindow> {
    #[cfg(feature = "bench")]
    if crate::bench::no_shadow() {
        return None;
    }
    ShadowWindow::create()
        .inspect_err(|err| warn!(%err, "no shadow window; the dock works without it"))
        .ok()
}

/// Applies dock settings edited while the app runs (until step 7 brings a
/// Settings window, editing settings.json is how they change). A thread
/// sleeps until a file in the data folder changes; a file that doesn't
/// parse is ignored until it does.
fn watch_settings(app: AppHandle) -> std::io::Result<()> {
    let dir = taskbar_guard::paths::data_dir();
    // Called once, by the start.
    let _ = FOLLOWS.set(app);
    std::thread::Builder::new()
        .name("settings".into())
        .spawn(move || {
            if let Err(err) = watch::watch(&dir, follow_settings) {
                warn!(%err, "settings changes apply at the next start");
            }
        })
        .map(drop)
}

/// The app, once the dock follows the settings.
static FOLLOWS: OnceLock<AppHandle> = OnceLock::new();

/// Applies the settings as they are now. Off the main thread.
pub fn follow_settings() {
    let Some(app) = FOLLOWS.get() else {
        return;
    };
    match crate::settings_write::read() {
        Ok(settings) => {
            crate::scenes::pins_changed();
            crate::tray_icons::set_places(settings.tray_icons);
            let _ = app.run_on_main_thread(move || {
                with_dock(|dock| dock.apply_settings(settings.dock));
            });
        }
        Err(err) => debug!(%err, "settings file not applied"),
    }
}

/// Takes the dock down: gives the taskbar's shortcuts back to Windows,
/// unhooks, gives the band back. Called on exit, before the taskbar is
/// restored.
/// The dock's window hears the shell's events: the dock handles them, but a
/// quit from the window and the key hook's reinstall come first, outside
/// the dock's own borrow (the exit takes the dock; a busy dock mustn't
/// skip the reinstall).
fn hear_shell(app: &AppHandle, hwnd: HWND) -> tauri::Result<()> {
    let quitting = app.clone();
    crate::local::time_set::start();
    shell_window::attach(
        hwnd,
        Box::new(move |event| {
            if event == ShellEvent::QuitNow {
                quit_from_window(&quitting);
                return;
            }
            if let Some(why) = rearm_for(event) {
                crate::shortcut::rearm_keys(why);
            }
            with_dock(|dock| dock.on_shell_event(event));
        }),
    )
    .map_err(|err| tauri::Error::Anyhow(err.into()))?;
    if !shell_window::watch_screen(hwnd) {
        warn!("memory: the lock screen or the display may go unheard");
    }
    Ok(())
}

/// After which shell events the keyboard hook is installed again: the
/// moments Windows most often removes a low-level hook without a word.
const fn rearm_for(event: ShellEvent) -> Option<kaleo_core::win::shortcut_keys::Rearm> {
    use kaleo_core::win::shortcut_keys::Rearm;
    match event {
        ShellEvent::Resumed => Some(Rearm::Resumed),
        ShellEvent::Locked(false) => Some(Rearm::Unlocked),
        ShellEvent::DisplayChanged | ShellEvent::Display(true) => Some(Rearm::DisplayChanged),
        _ => None,
    }
}

/// The quit's event loop hasn't started the exit: the dock's window runs
/// it instead (`crate::quit`). Any thread.
pub fn quit_now<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager as _;
    let Some(hwnd) = app
        .get_webview_window(LABEL)
        .and_then(|window| window.hwnd().ok())
    else {
        warn!("exit: no dock window to run the exit from");
        return;
    };
    shell_window::post(hwnd, ShellEvent::QuitNow);
}

/// On the dock's window, the event loop held: the exit's usual steps, then
/// the process ends (the loop would never let it).
fn quit_from_window(app: &AppHandle) {
    warn!(
        building = ?crate::surfaces::building(),
        "exit: the event loop is held; the exit runs from the dock's window"
    );
    if crate::app::exit_steps(app, "the dock's window") {
        crate::end_process(0);
    }
}

pub fn stop(_app: &AppHandle) {
    crate::shortcut::give_back_keys();
    DOCK.with(|cell| {
        if let Ok(mut dock) = cell.try_borrow_mut() {
            dock.take();
        } else {
            // Inside the dock's own handling (an exit run from within it):
            // the band stays until the process ends, when Windows drops it.
            warn!("exit: the dock was busy; its band goes with the process");
        }
    });
}

/// How deep a rectangle is, measured away from `edge`.
fn depth(rect: Rect, edge: Edge) -> i32 {
    match edge {
        Edge::Bottom | Edge::Top => rect.height(),
        Edge::Left | Edge::Right => rect.width(),
    }
}

impl DockController {
    fn on_watchdog_ready(&mut self, running: bool) {
        startup::mark("watchdog_ready");
        info!(
            startup_age_ms = kaleo_core::win::startup::process_age_ms(),
            running, "watchdog ready"
        );
        self.arrival = Arrival::Shown { running, frames: 0 };
        self.shadow_deferred = true;
        crate::dock_behind::hides(self.settings.hide != DockHide::Never);
        // Where it will stay: the band isn't claimed until the taskbar is
        // hidden, so nothing moves meanwhile.
        self.place();
        if self.settings.hide != DockHide::Never
            && let Some(placed) = self.placed
        {
            // Nothing of it is on the screen yet, and it comes without a
            // slide (KD-478).
            let taskbar = taskbar_guard::windows::primary_taskbar();
            crate::dock_behind::first_shows(&self.app, taskbar, placed.monitor);
        } else {
            crate::dock_behind::nothing_first(&self.app);
        }
        match &self.appbar {
            Some(appbar) => appbar.show(),
            None => {
                if let Err(err) = self.window.show() {
                    warn!(%err, "could not show the dock");
                }
            }
        }
        crate::startup_step(crate::StartupStep::Shown);
        shell_window::post(self.hwnd, ShellEvent::Shown);
        info!("dock shown over the taskbar; the taskbar hides once the dock has drawn");
    }

    /// A frame of the UI was drawn; see [`frame_drawn`]. The second report
    /// while shown hides the taskbar and claims the band.
    fn on_frame_drawn(&mut self) -> bool {
        let (running, frames) = match self.arrival {
            Arrival::Hidden => {
                debug!("the UI drew before the dock was shown; not counted");
                return false;
            }
            Arrival::TookOver => {
                if self.reloading {
                    self.reloading = false;
                    info!("memory: the dock page drew again");
                    self.show_shadow();
                    crate::dock_behind::look_again(&self.app);
                    crate::recycle::dock_drew_again();
                }
                return true;
            }
            Arrival::Shown { running, frames } => (running, frames.saturating_add(1)),
        };
        if frames < 2 {
            self.arrival = Arrival::Shown { running, frames };
            return false;
        }
        self.arrival = Arrival::TookOver;
        startup::mark("drawn_on_screen");
        self.show_shadow();
        watchdog::settled();
        kaleo_core::win::starting::over();
        crate::startup_step(crate::StartupStep::Painted);
        // Marked and logged when Explorer has done it (`TaskbarSettled`).
        self.hide_sent = Some(Instant::now());
        self.taskbar_call("hide the taskbar", move |taskbar| {
            let _ = taskbar.hide(running);
        });
        crate::update::started();
        crate::app::first_dock_drawn();
        // Asked for behind the hide, on the same thread: Explorer grants
        // the band once the taskbar is gone.
        self.place();
        self.auto_hide(Event::Arrived);
        self.watch_in_the_way();
        crate::shortcut::take_keys(&self.app);
        true
    }

    fn draw_deferred_shadow(&mut self) {
        self.shadow_deferred = false;
        if let Some(placed) = self.placed {
            self.draw_shadow(&placed);
        }
        self.show_shadow();
    }

    fn on_watchdog_lost(&mut self) {
        self.rehide = None;
        crate::shortcut::give_back_keys();
        self.taskbar_call("put the taskbar back", |taskbar| {
            let _ = taskbar.restore();
        });
        self.place();
    }

    /// Runs `change` on the taskbar from the Explorer thread, without
    /// waiting: Explorer answers each step (applying auto-hide alone can
    /// take it up to 1 s), and a slow or hung Explorer mustn't hold the
    /// dock. When it has finished, the dock is told
    /// ([`ShellEvent::TaskbarSettled`]) and logs how long Explorer took.
    fn taskbar_call(&self, what: &'static str, change: impl FnOnce(&mut Taskbar) + Send + 'static) {
        let taskbar = Arc::clone(&self.taskbar);
        let dock = self.hwnd.0 as isize;
        shell_calls::send(what, move || {
            let started = Instant::now();
            change(&mut lock(&taskbar));
            let explorer_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            info!(what, explorer_ms, "taskbar: Explorer has done it");
            shell_window::post(
                HWND(dock as *mut core::ffi::c_void),
                ShellEvent::TaskbarSettled,
            );
        });
    }

    /// The taskbar's state, unless a change to it is still running.
    fn taskbar_state(&self) -> Option<TaskbarState> {
        match self.taskbar.try_lock() {
            Ok(taskbar) => Some(taskbar.state()),
            Err(TryLockError::Poisoned(taskbar)) => Some(taskbar.into_inner().state()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// The fault put back, for CI (`fullscreen-ignored`): the dock takes
    /// no notice of a full-screen app and stays over it.
    #[cfg(all(windows, feature = "bench"))]
    fn fullscreen_ignored(&mut self, open: bool) {
        warn!(
            open,
            "dock: a full-screen app opened or closed, and the test build takes no notice"
        );
        self.keep_on_top("the test build takes no notice");
    }

    /// The dock steps back for a full-screen app (`open`) or comes back.
    fn set_fullscreen(&mut self, open: bool) {
        if self.fullscreen == open {
            return;
        }
        info!(open, "dock: a full-screen app opened or closed");
        self.fullscreen = open;
        self.watch_edge();
        cover::dock_stepped_back(open);
        crate::island::fullscreen(open);
        crate::scenes::fullscreen(open);
        crate::notifications::fullscreen(open);
        crate::recycle::sight_changed(&self.app, Change::Fullscreen(open));
        crate::widgets::sight_changed(Change::Fullscreen(open));
        if open {
            crate::panel::edit_put_away("a full-screen app opened");
            crate::dock_behind::covered();
            self.step_back();
            self.show_shadow();
        } else {
            self.keep_on_top("the full-screen app is gone");
            if self.over_the_desk() {
                crate::dock_behind::uncovered(&self.app);
            }
        }
    }

    /// Under every other window: a full-screen app has the screen.
    fn step_back(&self) {
        if let Some(appbar) = &self.appbar
            && let Err(err) = appbar.step_back()
        {
            warn!(%err, "dock: could not step back for a full-screen app");
        }
    }

    /// Whether an app has the dock's monitor now, by Windows' word or the
    /// dock's own look.
    fn fullscreen_seen(&self) -> Fullscreen {
        fullscreen_seen_on(self.fullscreen_monitor())
    }

    /// The monitor whose full-screen app counts: the dock's own, or the
    /// primary one before the dock is placed.
    fn fullscreen_monitor(&self) -> Option<Rect> {
        self.placed
            .map(|placed| placed.monitor)
            .or_else(|| primary_monitor().map(|(monitor, _)| monitor))
    }

    /// Windows said a full-screen app opened.
    fn fullscreen_opened(&mut self) {
        note_shell_answers();
        let seen = self.fullscreen_seen();
        info!(
            state = cover::shell_state(),
            window = seen.window,
            "dock: Windows said a full-screen app opened; its own word and the dock's look"
        );
        self.fullscreen_step(FullscreenHeard::Opened { seen: seen.any() }, seen.guard);
    }

    /// Windows said the full-screen app closed. A window that still fills
    /// the screen keeps the dock back until it goes.
    fn fullscreen_closed(&mut self) {
        let seen = self.fullscreen_seen();
        info!(
            state = cover::shell_state(),
            window = seen.window,
            "dock: Windows said the full-screen app closed; its own word and the dock's look"
        );
        let filled = self.fullscreen && seen.window;
        if filled {
            info!(
                "dock: Windows said the full-screen app closed, but an app still fills the screen"
            );
        }
        self.fullscreen_step(FullscreenHeard::Closed { filled }, seen.guard);
    }

    /// Looks whether an app has the screen, at a change of the window in
    /// front or when a look is due.
    ///
    /// Windows' word is asked on a thread of its own, as at a start
    /// ([`Self::fullscreen_ask`]): it waits on Explorer, and the dock can
    /// guard for hours with a look at every change of the window in front
    /// (KD-346). One look at a time: a change that comes while one is out
    /// is looked at once it is back, so the last look is never older than
    /// the last change. The answer comes to [`Self::fullscreen_looked`],
    /// by way of [`fullscreen_look_back`].
    ///
    /// With the app under the shown desktop the dock is over the place it
    /// comes back to, so its windows are looked at here and now, which asks
    /// Explorer nothing: it is busy putting the desktop back (KD-463).
    fn fullscreen_look(&mut self) {
        if self.fullscreen_watch == FullscreenWatch::Off {
            return;
        }
        if self.fullscreen_guard == Guard::UnderDesktop
            && self.fullscreen_monitor().is_some_and(cover::app_fills)
        {
            // One that is out began before the app was back.
            LOOK_OUT.set(LOOK_OUT.get().overtaken());
            self.fullscreen_found(Fullscreen {
                shell: false,
                window: true,
                guard: Guard::No,
            });
            return;
        }
        let (out, send) = LOOK_OUT.get().wanted();
        LOOK_OUT.set(out);
        if !send {
            return;
        }
        let monitor = self.fullscreen_monitor();
        let app = self.app.clone();
        let asked = std::thread::Builder::new()
            .name("fullscreen-look".to_owned())
            .spawn(move || {
                let seen = fullscreen_seen_on(monitor);
                let _ = app.run_on_main_thread(move || fullscreen_look_back(seen));
            });
        if let Err(err) = asked {
            warn!(%err, "dock: no thread to look whether an app has the whole screen");
            LOOK_OUT.set(LookOut::No);
        }
    }

    /// What [`Self::fullscreen_look`] found.
    fn fullscreen_looked(&mut self, seen: Fullscreen) {
        let (out, back) = LOOK_OUT.get().came_back(true);
        LOOK_OUT.set(out);
        if back.take && self.fullscreen_watch != FullscreenWatch::Off {
            self.fullscreen_found(seen);
        }
        if back.again {
            self.fullscreen_look();
        }
    }

    fn fullscreen_found(&mut self, seen: Fullscreen) {
        if seen.any() && !self.fullscreen {
            info!(
                shell = seen.shell,
                window = seen.window,
                "dock: a full-screen app, seen a moment after Windows' notice"
            );
        } else if !seen.any() && self.fullscreen && seen.guard != Guard::UnderDesktop {
            info!("dock: the full-screen app is gone, with no word from Windows; the dock is back");
        }
        self.fullscreen_step(FullscreenHeard::Looked { seen: seen.any() }, seen.guard);
    }

    /// Asks again whether an app has the screen, whatever Windows said
    /// last: at a start, after Explorer restarted and when the screens
    /// changed (KD-216). A band claimed again keeps out of the app's way.
    ///
    /// Windows' word is asked on a thread of its own: it waits on Explorer,
    /// which at a start or a change of screens can be busy for seconds, and
    /// on the UI thread that held the dock's first frame (run 51752052594,
    /// 1513 ms waiting for Windows' answer). The answer comes back to
    /// [`Self::fullscreen_answered`], by way of [`fullscreen_ask_back`].
    fn fullscreen_ask(&self, why: &'static str) {
        let monitor = self.fullscreen_monitor();
        let app = self.app.clone();
        let asked = std::thread::Builder::new()
            .name("fullscreen-ask".to_owned())
            .spawn(move || {
                let seen = fullscreen_seen_on(monitor);
                let _ = app.run_on_main_thread(move || fullscreen_ask_back(why, seen));
            });
        if let Err(err) = asked {
            warn!(%err, why, "dock: no thread to ask whether an app has the whole screen");
        }
    }

    /// Asks again on the window tracker's word of an overlay, or for an
    /// ask whose answer was lost, with that ask's own reason.
    fn fullscreen_ask_again(&self) {
        let why = ASK_LOST
            .take()
            .unwrap_or("a clear window came over a screen");
        self.fullscreen_ask(why);
    }

    /// Windows' word and the dock's own look, asked for by
    /// [`Self::fullscreen_ask`].
    fn fullscreen_answered(&mut self, why: &'static str, seen: Fullscreen) {
        if seen.any() != self.fullscreen {
            info!(
                why,
                shell = seen.shell,
                window = seen.window,
                "dock: asked again whether an app has the whole screen"
            );
        }
        self.fullscreen_step(FullscreenHeard::Asked { seen: seen.any() }, seen.guard);
        if self.fullscreen {
            self.step_back();
        } else if seen.guard == Guard::Overlay && self.autohide.hidden() {
            // A clear window that takes clicks (a picker, a recorder) came
            // over the hidden dock's strip: the edge would stay dead for as
            // long as it is there (KD-405). Once for each such window.
            self.keep_on_top("a clear window came over the hidden dock");
        }
    }

    /// `guard`: a clear overlay fills a screen and no app has it by
    /// Windows' word, or that app is under the shown desktop. The watch
    /// then guards where it would rest (`FullscreenWatch::step_under`,
    /// KD-346, KD-463).
    fn fullscreen_step(&mut self, heard: FullscreenHeard, guard: Guard) {
        let overlay = guard == Guard::Overlay;
        let (watch, step) = self
            .fullscreen_watch
            .step_under(heard, self.fullscreen, guard);
        let under = guard == Guard::UnderDesktop;
        if under != (self.fullscreen_guard == Guard::UnderDesktop) {
            info!(
                under,
                "dock: the full-screen app went under the shown desktop, or that is over; under it the dock is back, and it steps aside when the app is back"
            );
        }
        self.fullscreen_guard = guard;
        if !matches!(heard, FullscreenHeard::Looked { .. }) {
            LOOK_OUT.set(LOOK_OUT.get().overtaken());
        }
        let guards = watch == FullscreenWatch::GuardingOverlay;
        if !under && guards != (self.fullscreen_watch == FullscreenWatch::GuardingOverlay) {
            // The watch's new state and what was heard say why the guard
            // ended: the overlay went (Off), an app took the screen
            // (Watching), or Windows sent a notice of its own (Waiting).
            info!(
                guards,
                watch = ?watch,
                heard = ?heard,
                overlay,
                "dock: a clear window is over the whole screen and the dock guards under it, or that guard ended; while it guards the dock looks at each change of the window in front"
            );
        }
        self.fullscreen_watch = watch;
        kaleo_core::win::apps::watch_fullscreen(watch.hears_windows());
        match step {
            FullscreenStep::Set(open) => self.set_fullscreen(open),
            FullscreenStep::LookIn(ms) => self.look_for_fullscreen(ms),
            FullscreenStep::SetAndLookIn(open, ms) => {
                self.set_fullscreen(open);
                self.look_for_fullscreen(ms);
            }
            FullscreenStep::StayOnTop => {
                // It keeps guarding: a game that fills the screen later
                // still gets it (KD-211, round 2B).
                // Owner's PC on 5b3b640: after Windows took a Win+T, a
                // plain window covered the dock until a display change
                // put it back on top, with nothing logged.
                warn!(
                    "dock: Windows said a full-screen app opened, but none has the screen; the dock stays on top"
                );
                if overlay && !self.autohide.hidden() {
                    // Not over a picker: what it picks from is the screen
                    // as it is, the dock too.
                    self.look_on_top("a clear window is over the screen");
                } else {
                    self.keep_on_top("no app has the screen");
                }
            }
            FullscreenStep::Nothing => {}
        }
    }

    /// Looks again in `ms`, unless a look is already on its way.
    fn look_for_fullscreen(&mut self, ms: u64) {
        if self.fullscreen_looks_out > 0 {
            return;
        }
        self.fullscreen_looks_out = 1;
        let dock = self.hwnd.0 as isize;
        let spawned = std::thread::Builder::new()
            .name("fullscreen look".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                shell_window::post(
                    HWND(dock as *mut core::ffi::c_void),
                    ShellEvent::FullscreenLook,
                );
            });
        if spawned.is_err() {
            self.fullscreen_looks_out = 0;
            warn!("dock: could not look again for a full-screen app");
        }
    }

    /// What is looked at again after the PC was away: Keep awake whose time
    /// ran out ends, a wallpaper that was due comes up, a moment that began
    /// or ended is seen, and the clock is read again.
    fn woke(&mut self) {
        crate::keep_awake::check();
        crate::wallpapers::woke();
        crate::moments::woke();
        crate::island_aside::look_again();
        crate::local::time_set::look(&self.app);
    }

    /// The screen went off or on. On laptops with Modern Standby Windows
    /// may never send the resume message: the screen coming on after a
    /// while off counts as waking up too (KD-224).
    fn display_seen(&mut self, on: bool) {
        if !on {
            self.display_off_at.get_or_insert_with(Instant::now);
            return;
        }
        let Some(off_at) = self.display_off_at.take() else {
            return;
        };
        if screen_on_is_a_wake(off_at.elapsed()) {
            info!(
                off_s = off_at.elapsed().as_secs(),
                "dock: the screen is on again after a while; looking again as after a wake"
            );
            self.woke();
        }
    }

    /// Windows brought its own taskbar to the front (Win+T, Win+B).
    fn taskbar_in_front(&mut self) {
        if !self.fullscreen {
            info!("dock: Windows brought its own taskbar forward; the dock stays on top");
            self.keep_on_top("Windows brought its taskbar forward");
        }
    }

    fn on_shell_event(&mut self, event: ShellEvent) {
        match event {
            ShellEvent::AppBarPositionChanged => {
                if self.within_placement_budget() {
                    self.place();
                }
            }
            ShellEvent::DisplayChanged => {
                // A menu or panel open now would keep its old pixels at a
                // new scale, cut off and away from its tile (KD-220): it
                // closes, as for a change of edge.
                crate::menu::close_now();
                crate::panel::close_now();
                self.own_change();
                self.place();
                self.fullscreen_ask("the screens changed");
                // A screen that is back gets its own wallpaper.
                crate::wallpapers::screens_changed();
            }
            ShellEvent::TaskbarInFront => self.taskbar_in_front(),
            ShellEvent::PlaceLost => self.look_on_top("its place was taken"),
            #[cfg(all(windows, feature = "bench"))]
            ShellEvent::FullscreenApp(open) if crate::bench::fullscreen_ignored() => {
                self.fullscreen_ignored(open);
            }
            ShellEvent::FullscreenApp(true) => self.fullscreen_opened(),
            ShellEvent::FullscreenApp(false) => self.fullscreen_closed(),
            ShellEvent::FullscreenLook => {
                self.fullscreen_looks_out = self.fullscreen_looks_out.saturating_sub(1);
                self.fullscreen_look();
            }
            ShellEvent::FullscreenAsk => self.fullscreen_ask_again(),
            ShellEvent::FullscreenLookAgain => self.fullscreen_look(),
            ShellEvent::FullscreenStirred => {
                kaleo_core::win::apps::fullscreen_looked();
                if self.fullscreen_watch.hears_windows() {
                    self.fullscreen_look();
                }
            }
            ShellEvent::TaskbarCreated => {
                info!("Explorer restarted; claiming the dock band again");
                self.appbar = None;
                self.taskbar_call("hide the new taskbar", |taskbar| {
                    let _ = taskbar.shell_started();
                });
                self.place();
                self.fullscreen_ask("Explorer restarted");
                crate::tray_icons::rebind();
                kaleo_core::win::desktop_layer::explorer_started();
            }
            ShellEvent::Resumed => {
                self.taskbar_call("hide the taskbar after sleep", |taskbar| {
                    taskbar.reassert();
                });
                self.place();
                self.woke();
                crate::popup_blur::woke();
            }
            // Handled before the dock is borrowed (`quit_from_window`).
            ShellEvent::QuitNow => {}
            ShellEvent::SessionEnding => {
                // Sign-out or shutdown: put everything back now. The process
                // may be ended as soon as this returns.
                self.rehide = None;
                crate::shortcut::give_back_keys();
                self.restore_before_the_end();
            }
            ShellEvent::TaskbarSettled => self.on_taskbar_settled(),
            ShellEvent::BandAnswered => self.place_by(Band::Granted),
            ShellEvent::TimeSet => crate::local::time_set::heard(&self.app),
            ShellEvent::SettingsChanged => {
                // The wallpaper, the app theme, transparency effects or high
                // contrast may have changed: the surfaces turn solid or back
                // to glass if transparency effects did, the tone looks again,
                // the clock reads the regional format again, and the shadow
                // is redrawn only if its look actually changed.
                crate::solid::settings_changed(&self.app);
                crate::tone::settings_changed();
                crate::settings_window::windows_changed();
                crate::page_scale::windows_changed(&self.app);
                crate::tray::settings_changed();
                crate::widgets::settings_changed();
                crate::local::time_set::look(&self.app);
                self.redraw_shadow();
                // Also how Windows says that the work area changed.
                self.look_at_area();
            }
            ShellEvent::Shown => {
                self.draw_deferred_shadow();
                self.fullscreen_ask("the dock is shown");
            }
            ShellEvent::Locked(locked) => {
                if locked {
                    crate::keep_awake::locked();
                    crate::panel::edit_put_away("the PC is locked");
                }
                crate::recycle::sight_changed(&self.app, Change::Locked(locked));
                crate::dock_behind::screen_dark(&self.app, &crate::dock_behind::LOCKED, locked);
                crate::widgets::sight_changed(Change::Locked(locked));
            }
            ShellEvent::Display(on) => {
                crate::recycle::sight_changed(&self.app, Change::Display(on));
                crate::dock_behind::screen_dark(&self.app, &crate::dock_behind::DISPLAY_OFF, !on);
                crate::widgets::sight_changed(Change::Display(on));
                self.display_seen(on);
            }
            ShellEvent::DragEscape => {
                // Esc is given back at once: even if the UI never answers,
                // it holds at most this one press.
                self.catch_escape(false);
                // The Windows taskbar tile holds Esc too, while Enter on
                // it has the taskbar up with the keyboard in it.
                if crate::windows_tray::escape(self.hwnd) {
                    return;
                }
                info!("drag: Esc pressed, the drag is cancelled");
                crate::ipc::drag_escape(&self.app);
            }
        }
    }

    /// Sign-out or shutdown: the process may be ended as soon as the
    /// message returns, so the restore is waited for (`app::restore_at_the_end`).
    fn restore_before_the_end(&self) {
        crate::app::restore_at_the_end(&self.taskbar);
    }

    /// A taskbar change sent to Explorer has finished.
    fn on_taskbar_settled(&mut self) {
        if let Some(sent) = self.hide_sent.take() {
            startup::mark("taskbar_hidden");
            info!(
                startup_age_ms = kaleo_core::win::startup::process_age_ms(),
                since_drawn_ms = u64::try_from(sent.elapsed().as_millis()).unwrap_or(u64::MAX),
                "the dock is on screen and drawn: taskbar hidden"
            );
        }
        if let Some(state) = self.taskbar_state() {
            self.watch_taskbar(state);
        }
        self.place();
        if self.arrival == Arrival::TookOver {
            crate::dock_behind::taskbar_gone();
        }
        // The taskbar was behind the dock, or is there again.
        if self.over_the_desk() {
            crate::dock_behind::settled(&self.app);
        }
        crate::desktop_names::taskbar_settled(&self.app);
    }

    /// Hooks the current taskbar window so we hear when Windows shows it.
    fn watch_taskbar(&mut self, state: TaskbarState) {
        let hidden_full = matches!(
            state,
            TaskbarState::Hidden {
                mode: kaleo_core::HideMode::Full
            }
        );
        if !hidden_full {
            self.rehide = None;
            return;
        }
        let taskbar = taskbar_guard::windows::primary_taskbar();
        // Already watched: the hook stays on, so no show goes unheard while
        // it is taken off and put on again (KD-399), and a hold or a fight's
        // pause runs on. Explorer may show it again as it settles.
        if self.rehide.is_some() && taskbar.is_some_and(rehide::watches) {
            rehide::settling();
            rehide::look();
            return;
        }
        self.rehide = None;
        self.rehide = taskbar.and_then(RehideHook::install);
    }

    /// The dock changes the screen's layout itself (its edge, its size or
    /// band, or Windows' display scale): for [`ShowRate::SETTLE`] Windows'
    /// answers are no fight. It shows its taskbar again many times as it
    /// lays the screen out (each is still hidden at once), and each show
    /// and hide moves every band; counted, they paused the hiding for 30 s
    /// and the placing for 10 (Design shots, edge change and live scale).
    fn own_change(&mut self) {
        let now = Instant::now();
        rehide::settling();
        self.placements = 0;
        self.placement_window_start = now;
        self.placements_settle_until = Some(now + ShowRate::SETTLE);
    }

    fn within_placement_budget(&mut self) -> bool {
        if self
            .placements_settle_until
            .is_some_and(|until| Instant::now() < until)
        {
            return true;
        }
        if self.placement_window_start.elapsed() > PLACEMENT_WINDOW {
            self.placement_window_start = Instant::now();
            self.placements = 0;
        }
        self.placements += 1;
        if self.placements == MAX_PLACEMENTS + 1 {
            warn!("the dock band keeps being moved; pausing for a few seconds");
        }
        self.placements <= MAX_PLACEMENTS
    }

    /// Reserves the band on the primary monitor (if the user keeps windows
    /// clear of the dock) and works out where the glass and window go.
    /// Before the taskbar is hidden the band isn't asked for (Windows would
    /// put it above the taskbar): the dock goes where it will be once the
    /// taskbar is gone.
    fn layout(&mut self, band: Band) -> Option<Placed> {
        let Some((monitor, scale)) = primary_monitor() else {
            warn!("no primary monitor");
            return None;
        };
        let appbar = self
            .appbar
            .get_or_insert_with(|| AppBar::register(self.hwnd, APPBAR_CALLBACK));
        // A dock that hides itself, by either choice, floats and reserves
        // nothing, so windows keep their size when it comes and goes
        // (KD-067: "When a window is in the way" kept its room).
        let hides = self.settings.hide != DockHide::Never;
        let layout = DockLayout::new(
            self.settings.size,
            self.settings.reserve_space && !hides,
            scale,
        );
        let band = if self.arrival != Arrival::TookOver {
            kaleo_core::appbar::proposed_band(monitor, self.edge, layout.reserved())
        } else if band == Band::Ask {
            appbar.reserve(self.edge, monitor, layout.reserved())
        } else {
            appbar.granted(self.edge, monitor, layout.reserved())
        };
        Some(Placed {
            layout,
            scale,
            monitor,
            window: if hides {
                layout.window_to_edge(monitor, band, self.edge)
            } else {
                layout.window(monitor, band, self.edge)
            },
            glass: layout.glass(monitor, band, self.edge),
        })
    }

    /// Puts the dock at the top of the topmost windows, an open menu or
    /// panel of ours still over it, and looks whether it got there. Not
    /// while an app has the whole screen.
    fn keep_on_top(&mut self, why: &'static str) {
        if self.fullscreen {
            return;
        }
        let Some(appbar) = &self.appbar else {
            return;
        };
        if let Err(err) = appbar.raise(self.shadow_window()) {
            warn!(why, %err, "dock: Windows refused the dock its place on top");
        }
        self.show_shadow();
        self.look_on_top(why);
    }

    fn shadow_window(&self) -> Option<HWND> {
        self.shadow.as_ref().map(ShadowWindow::hwnd)
    }

    /// Reads how the dock stands among the windows, and has it take its
    /// place back if a plain window is over it or could be (KD-405): at
    /// most ten times in five seconds ([`OnTop`]), so a program that keeps
    /// taking it isn't fought. The strip of a hidden one goes back all the
    /// same, once a second at most: without it the edge is dead (KD-425).
    fn look_on_top(&mut self, why: &'static str) {
        if self.fullscreen || self.arrival == Arrival::Hidden || on_top_once() {
            return;
        }
        let Some(appbar) = &self.appbar else {
            return;
        };
        let was = appbar.standing();
        let at = if why == COMES_IN {
            Dock::Called
        } else if self.autohide.hidden() {
            Dock::Hidden
        } else {
            Dock::Shown
        };
        match self.on_top.look(was, at, Instant::now()) {
            Mend::Nothing => {}
            Mend::LookIn(wait) => self.look_on_top_in(wait),
            Mend::Rest(wait) => {
                warn!(
                    why,
                    ?at,
                    rest_s = OnTop::REST.as_secs(),
                    "dock: something keeps taking the dock's place on top; leaving it for a while"
                );
                self.look_on_top_in(wait);
            }
            Mend::Strip => {
                let answer = appbar.raise_anew(self.shadow_window());
                debug!(
                    why,
                    holds = appbar.standing().holds(),
                    refused = answer.err().map(|err| err.to_string()),
                    "dock: hidden, and its strip at the edge was under a window; it goes back on top"
                );
            }
            Mend::TakeBack => {
                let answer = appbar.raise_anew(self.shadow_window());
                let now = appbar.standing();
                self.show_shadow();
                if now.holds() {
                    info!(
                        why,
                        was_topmost = was.topmost,
                        was_under = was.under,
                        "dock: it was not on top of the plain windows; it is again"
                    );
                } else {
                    // Windows' yes or no, and what came of it: a yes with
                    // the dock still under a window is what nothing said.
                    warn!(
                        why,
                        was_topmost = was.topmost,
                        was_under = was.under,
                        topmost = now.topmost,
                        under = now.under,
                        refused = answer.err().map(|err| err.to_string()),
                        "dock: it is not on top of the plain windows, and asking again did not help"
                    );
                }
            }
        }
    }

    /// Has the dock look again in `wait` how it stands, unless a look is on
    /// its way by then. Told as a shell event, which waits while the dock is
    /// busy.
    fn look_on_top_in(&mut self, wait: Duration) {
        let now = Instant::now();
        let due = now + wait;
        if self.on_top_due.is_some_and(|at| now <= at && at <= due) {
            return;
        }
        self.on_top_due = Some(due);
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(wait).await;
            shell_window::tell(ShellEvent::PlaceLost);
        });
    }

    /// Puts the dock in its final place, ending any gap animation. Does
    /// nothing visible when nothing changed: the shell answers every move
    /// with a "position changed" that lands back here.
    fn place(&mut self) {
        self.place_by(Band::Ask);
    }

    /// As [`Self::place`], with the band asked of Explorer again, or the
    /// one it has granted (when its answer comes).
    fn place_by(&mut self, band: Band) {
        let was_moving = self.moving.take().is_some();
        let Some(placed) = self.layout(band) else {
            return;
        };
        // The band may be new although the dock stays where it is: that is
        // how it goes at every start, once the taskbar is hidden.
        self.look_at_area();
        if !was_moving
            && self
                .placed
                .is_some_and(|old| old.window == placed.window && old.layout == placed.layout)
        {
            return;
        }
        let window = self.window_for(&placed);
        self.move_window(window);
        info!(
            window = ?placed.window,
            scale = placed.scale,
            reserved = placed.layout.reserved(),
            "dock placed"
        );
        self.placed = Some(placed);
        crate::dock_behind::placed(&self.app, placed.glass);
        if let Some(watch) = &self.in_the_way {
            watch.set_glass(placed.glass);
        }
        // The window was moved: give it its clip again, whatever it had.
        self.clipped = None;
        self.apply_reach();
        crate::tone::placed(placed.monitor, placed.glass);
        crate::desktop_names::dock_over(&self.app, self.settings.hide != DockHide::Never);
        let beside = area_beside(placed.monitor, self.edge, placed.layout.reserved());
        // Before the taskbar is hidden Windows still counts its room, not
        // the dock's: the widgets go where they will be, as the dock does.
        let area = if self.arrival == Arrival::TookOver {
            monitor::work_area(placed.monitor).unwrap_or(beside)
        } else {
            beside
        };
        self.tell_area(area, &placed);
        self.draw_shadow(&placed);
        self.show_shadow();
        self.publish(&placed, window, 0);
    }

    /// Gives the widgets, the Island and the toast the work area.
    fn tell_area(&mut self, area: Rect, placed: &Placed) {
        self.area = Some(area);
        crate::widgets::area_changed(area, placed.scale);
        // The Island's choice for windows under it (KD-419), as saved.
        crate::island_aside::set_mode(self.settings.island);
        crate::island::area_changed(area, placed.glass, self.edge, placed.monitor, placed.scale);
        crate::notifications::area_changed(area, placed.glass, placed.scale);
    }

    /// Looks at the work area once Windows has finished changing it.
    fn look_at_area(&mut self) {
        if self.arrival != Arrival::TookOver {
            return;
        }
        self.area_looks += 1;
        let look = self.area_looks;
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(AREA_SETTLE).await;
            let _ = app.run_on_main_thread(move || with_dock(|dock| dock.area_settled(look)));
        });
    }

    fn area_settled(&mut self, look: u64) {
        let Some(placed) = self.placed.filter(|_| look == self.area_looks) else {
            return;
        };
        // Explorer is away, or the taskbar is being hidden or put back: the
        // dock is placed again after that, which looks again.
        if self.taskbar_state().is_none() || taskbar_guard::windows::primary_taskbar().is_none() {
            return;
        }
        self.put_window_back(&placed);
        let Some(area) = monitor::work_area(placed.monitor) else {
            return;
        };
        if self.room_lost(area, &placed) {
            return;
        }
        if self.area != Some(area) {
            info!(?area, "dock: the work area changed");
            self.tell_area(area, &placed);
        }
    }

    /// Below Windows 11, puts the window back where it belongs if somebody else
    /// moved it, a few times at most, and looks again after that (KD-638).
    /// [`Self::place`] can't: it goes by the place the dock was given last.
    fn put_window_back(&mut self, placed: &Placed) {
        // The build number behind it is read once, for the glass (KD-634).
        let eleven = kaleo_core::win::version::has_host_backdrop();
        let Some((stands, belongs)) = below_eleven(eleven, || {
            let stands = self.appbar.as_ref().and_then(AppBar::stands);
            (stands, self.window_for(placed))
        }) else {
            return;
        };
        // On its way to a new gap it spans both places.
        if self.moving.is_some() {
            return;
        }
        let in_place = !moved_away(stands, belongs);
        match self.window_back.look(in_place, Instant::now()) {
            RoomStep::Clear | RoomStep::Rest => {}
            RoomStep::GiveUp => {
                info!(
                    ?stands,
                    ?belongs,
                    "dock: its window doesn't stay in its place"
                );
            }
            RoomStep::Ask => {
                info!(
                    ?stands,
                    ?belongs,
                    "dock: its window was moved away; put back"
                );
                self.move_window(belongs);
                // As after every move ([`Self::place_by`]).
                self.clipped = None;
                self.apply_reach();
                self.look_at_area();
            }
        }
    }

    /// Whether Windows gave the dock's room away and it was asked for again.
    /// Nobody is told of such an area: it is looked at again after that.
    fn room_lost(&mut self, area: Rect, placed: &Placed) -> bool {
        let reserved = placed.layout.reserved();
        if reserved <= 0 {
            return false;
        }
        let Some(appbar) = &self.appbar else {
            return false;
        };
        let Some(band) = appbar.answered(self.edge, placed.monitor, reserved) else {
            return false;
        };
        match self.room.look(keeps_clear(area, band), Instant::now()) {
            RoomStep::Clear | RoomStep::Rest => false,
            RoomStep::GiveUp => {
                info!(?area, ?band, "dock: Windows doesn't give its room back");
                false
            }
            RoomStep::Ask => {
                info!(
                    ?area,
                    ?band,
                    "dock: Windows gave its room away; asked again"
                );
                appbar.reserve_again(self.edge, placed.monitor, reserved);
                self.look_at_area();
                true
            }
        }
    }

    /// Applies dock settings changed on disk. Turning "Keep windows clear of
    /// the dock" on or off moves the glass between its 20 px and 8 px gaps;
    /// that move is animated by the UI with a transform. Everything else
    /// just places the dock again.
    fn apply_settings(&mut self, settings: DockSettings) {
        if settings.clock_seconds != self.settings.clock_seconds {
            info!(seconds = settings.clock_seconds, "clock seconds changed");
            crate::tray::set_seconds(settings.clock_seconds);
            self.settings.clock_seconds = settings.clock_seconds;
        }
        if settings.tray_order != self.settings.tray_order {
            info!(order = ?settings.tray_order.tiles(), "tray order changed");
            crate::tray::set_order(settings.tray_order);
            self.settings.tray_order = settings.tray_order;
        }
        if settings.island != self.settings.island {
            // The Island's own: nothing of the dock moves for it.
            crate::island_aside::set_mode(settings.island);
            self.settings.island = settings.island;
        }
        if settings == self.settings {
            return;
        }
        // A hidden dock comes straight to its new place as it slides back.
        let gap_only = settings.size == self.settings.size && !self.autohide.hidden();
        info!(?settings, "dock settings changed");
        self.own_change();
        let edge_changed = settings.edge != self.settings.edge;
        self.settings = settings;
        self.auto_hide(Event::ModeChanged(settings.hide));
        let over = settings.hide != DockHide::Never;
        if crate::dock_behind::mode(&self.app, over, self.over_the_desk()) {
            self.redraw_shadow();
        }
        self.watch_in_the_way();
        if edge_changed {
            self.change_edge(settings.edge);
            return;
        }
        let from = self
            .placed
            .filter(|_| gap_only && self.arrival != Arrival::Hidden && !self.fullscreen);
        let Some(from) = from else {
            self.place();
            return;
        };
        let Some(to) = self.layout(Band::Ask) else {
            return;
        };
        // The window covers both places while the glass travels, then
        // shrinks to the new place once the UI has anchored the glass to
        // the side that stays put.
        let span = self.window_for(&from).union(&self.window_for(&to));
        let travel =
            span.outer_offset(&from.glass, self.edge) - span.outer_offset(&to.glass, self.edge);
        if travel == 0 {
            // Only the window changed (hiding turned on or off while
            // floating): the glass stays where it is.
            self.place();
            return;
        }
        self.move_window(span);
        if let Some(shadow) = &self.shadow {
            shadow.hide();
        }
        self.move_count += 1;
        let token = self.move_count;
        self.moving = Some((token, to));
        self.clipped = None;
        self.apply_reach();
        self.publish(&to, span, travel);
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(MOVE_TIMEOUT).await;
            let _ = app.run_on_main_thread(move || with_dock(|dock| dock.settle(Some(token))));
        });
    }

    /// Ends the gap animation `token` (or whichever is running): the window
    /// shrinks to the glass's final place and the shadow comes back.
    fn settle(&mut self, token: Option<u64>) {
        let Some((current, placed)) = self.moving else {
            return;
        };
        if token.is_some_and(|token| token != current) {
            return;
        }
        if token.is_some() {
            warn!("the dock UI did not finish its move in time");
        }
        self.moving = None;
        let window = self.window_for(&placed);
        self.move_window(window);
        self.placed = Some(placed);
        crate::dock_behind::placed(&self.app, placed.glass);
        if let Some(watch) = &self.in_the_way {
            watch.set_glass(placed.glass);
        }
        // The window was moved: give it its clip again, whatever it had.
        self.clipped = None;
        self.apply_reach();
        self.draw_shadow(&placed);
        self.show_shadow();
        self.publish(&placed, window, 0);
        info!(window = ?placed.window, reserved = placed.layout.reserved(), "dock moved");
    }

    /// The window for `placed`: the glass's place grown inward by the room
    /// for magnified icons, whether or not the pointer is on the dock.
    fn window_for(&self, placed: &Placed) -> Rect {
        let room = HOVER_ROOM_DIP * self.settings.size.height() / kaleo_core::tokens::DOCK_HEIGHT_M
            * placed.scale;
        // A few dozen pixels at most.
        #[allow(clippy::cast_possible_truncation)]
        let room = room.ceil() as i32;
        placed.window.grown_inward(self.edge, room)
    }

    /// The parts of `placed`'s window that show and take the pointer now,
    /// in the window's own pixels: the glass's band and the magnified
    /// icons; all of it while the glass travels (the window spans both
    /// places) or a drag lifts something into the room.
    fn hit(&self, placed: &Placed) -> Clip {
        #[cfg(all(windows, feature = "bench"))]
        if crate::bench::no_clip() {
            return Clip::Whole;
        }
        if matches!(self.edge_change, Some(EdgeChange::Moved(_))) {
            return Clip::Veil;
        }
        if self.autohide.hidden()
            && self.edge_change.is_none()
            && !matches!(self.slide, Slide::Out(_))
        {
            let window = self.window_for(placed);
            return Clip::Parts(vec![edge_strip(
                window.width(),
                window.height(),
                self.edge,
                STRIP_PX,
            )]);
        }
        if self.moving.is_some() || self.raised.lifted {
            return Clip::Whole;
        }
        Clip::Parts(kaleo_core::appbar::hit_parts(
            self.window_for(placed),
            placed.window,
            &self.raised.icons,
        ))
    }

    /// Clips the window to the parts that show and take the pointer now.
    /// Only the clip changes: the window keeps its size and place, so the
    /// glass and the icons never move, and the clear room above them lets
    /// the pointer through.
    fn apply_reach(&mut self) {
        let Some(placed) = self.placed else {
            return;
        };
        let hit = self.hit(&placed);
        if self.clipped.as_ref() == Some(&hit) {
            self.watch_edge();
            return;
        }
        match &hit {
            Clip::Whole => kaleo_core::win::popup::clip(self.hwnd, None),
            Clip::Parts(parts) => kaleo_core::win::popup::clip_parts(self.hwnd, parts),
            Clip::Veil => kaleo_core::win::popup::veil(self.hwnd),
        }
        self.clipped = Some(hit);
        self.watch_edge();
    }

    /// Has Windows say when the pointer is on the strip of a hidden dock,
    /// and nothing while the dock is out or an app has the whole screen.
    fn watch_edge(&mut self) {
        let away = self.autohide.hidden()
            && self.edge_change.is_none()
            && self.slide == Slide::Still
            && !self.fullscreen;
        let strip = self.placed.filter(|_| away).map(|placed| {
            let window = self.window_for(&placed);
            edge_strip(window.width(), window.height(), self.edge, STRIP_PX)
                .offset(window.left, window.top)
        });
        #[cfg(feature = "bench")]
        let strip = strip.filter(|_| !crate::bench::edge_page_only());
        if strip.is_some() && self.edge_pointer.is_none() {
            let app = self.app.clone();
            let notify = move || {
                let _ = app.run_on_main_thread(|| with_dock(|dock| dock.auto_hide(Event::AtEdge)));
            };
            match EdgePointer::start(self.hwnd, notify) {
                Ok(watch) => self.edge_pointer = Some(watch),
                Err(err) => warn!(%err, "dock: only the page says that the pointer is at the edge"),
            }
        }
        if let Some(watch) = &self.edge_pointer {
            watch.watch(strip);
        }
    }

    /// Moves the dock to `rect`, on top of the other windows, or where it
    /// is among them while an app has the whole screen.
    fn move_window(&mut self, rect: Rect) {
        let Some(appbar) = &self.appbar else {
            return;
        };
        let moved = if self.fullscreen {
            appbar.resize_window(rect)
        } else {
            appbar.move_window(rect)
        };
        if let Err(err) = moved {
            warn!(%err, "could not move the dock");
        }
        self.look_on_top("the dock was placed");
    }

    /// Tells the UI where the glass is inside `window` and how far it just
    /// travelled toward the screen edge (0 when it didn't move).
    fn publish(&self, placed: &Placed, window: Rect, travel: i32) {
        crate::apps::set_icon_px(kaleo_core::apps::icon_px(
            self.settings.size.height(),
            placed.scale,
        ));
        let px = |value: i32| u32::try_from(value).unwrap_or_default();
        publish_placement(
            &self.app,
            DockPlacement {
                edge: self.edge.into(),
                size: self.settings.size.into(),
                reserve: placed.layout.reserve,
                glass_px: px(placed.layout.height),
                gap_px: px(window.outer_offset(&placed.glass, self.edge)),
                grown_px: if travel == 0 && self.moving.is_none() {
                    px(depth(window, self.edge) - depth(placed.window, self.edge))
                } else {
                    0
                },
                move_px: travel,
                window_width_px: px(window.width()),
                window_height_px: px(window.height()),
                hidden: match self.edge_change {
                    Some(EdgeChange::Leaving(_) | EdgeChange::Moved(_)) => true,
                    Some(EdgeChange::Arriving) => false,
                    None => self.autohide.hidden(),
                },
                changing: self.edge_change.is_some(),
            },
        );
    }

    /// Holds Esc for a drag (`on`), or gives it back.
    fn catch_escape(&self, on: bool) {
        use std::sync::atomic::Ordering;
        if on == ESCAPE_HELD.load(Ordering::SeqCst) {
            return;
        }
        let done = shell_window::catch_escape(self.hwnd, on);
        ESCAPE_HELD.store(on && done, Ordering::SeqCst);
        if on && !done {
            warn!("drag: Esc could not be held; Esc won't cancel this drag");
        }
    }

    /// Draws the shadow again for a new tone or system setting.
    fn redraw_shadow(&mut self) {
        if self.moving.is_none()
            && let Some(placed) = self.placed
        {
            self.draw_shadow(&placed);
            self.show_shadow();
        }
    }

    /// Redraws the shadow bitmap if its look changed, else just moves it.
    fn draw_shadow(&mut self, placed: &Placed) {
        if self.shadow_deferred {
            return;
        }
        let Some(shadow) = &mut self.shadow else {
            return;
        };
        let glass = placed.glass;
        let spec = ShadowSpec::clear(
            glass.width(),
            glass.height(),
            placed.scale,
            crate::tone::dock().is_dark(),
        );
        match shadow.update(spec, glass) {
            Ok(Some(redraw)) => info!(
                shadow_render_us = redraw.render_us,
                shadow_bytes = redraw.bytes,
                "shadow drawn"
            ),
            Ok(None) => {}
            Err(err) => warn!(%err, "shadow not drawn"),
        }
    }

    /// The shadow shows with the dock, below it, except behind full-screen
    /// apps, in high contrast, while the glass is moving, while it is
    /// hidden or sliding and while the page loads again after a recycle.
    fn show_shadow(&self) {
        self.show_blur();
        let Some(shadow) = &self.shadow else {
            return;
        };
        // Until its page has drawn, the dock is a shadow around nothing.
        if self.arrival == Arrival::TookOver
            && !self.shadow_deferred
            && !self.fullscreen
            && !self.reloading
            && self.moving.is_none()
            && !self.autohide.hidden()
            && self.slide == Slide::Still
            && self.edge_change.is_none()
            && !theme::high_contrast()
        {
            shadow.show_below(self.hwnd);
        } else {
            shadow.hide();
        }
    }

    /// Windows' blur behind the glass while a window is behind the dock and
    /// the dock's look is one for that (`crate::glass::dock_blurs`, KD-661):
    /// a visual of its own under the page, in the glass's shape. It can't
    /// slide in step with the page, so it goes as the glass leaves and comes
    /// as that is all but there.
    fn show_blur(&self) {
        let Some(placed) = self.placed else {
            return;
        };
        let there = match self.slide {
            Slide::Still => true,
            Slide::In(token) => self.all_but_in == Some(token),
            Slide::Out(_) => false,
        };
        let shows = crate::glass::dock_blurs()
            && !crate::solid::is_solid()
            && matches!(self.arrival, Arrival::Shown { .. } | Arrival::TookOver)
            && !self.fullscreen
            && !self.reloading
            && self.moving.is_none()
            && !self.autohide.hidden()
            && there
            && self.edge_change.is_none()
            && !theme::high_contrast();
        if !shows {
            backdrop::off(self.hwnd);
            return;
        }
        let window = self.window_for(&placed);
        let glass = placed.glass.offset(-window.left, -window.top);
        let radius = to_px(self.corners(), placed.scale);
        backdrop::shape(self.hwnd, Some((glass, radius)));
        let ms = if theme::animations_on() {
            BLUR_IN_MS
        } else {
            0
        };
        if backdrop::on_softly(self.hwnd, ms) {
            crate::dock_behind::blur_came(&self.app);
        }
    }

    /// How round the glass is, in DIP (src/dock/Dock.css).
    fn corners(&self) -> f64 {
        match (self.edge, self.settings.size) {
            (Edge::Bottom | Edge::Top, _) => kaleo_core::tokens::DOCK_RADIUS,
            (Edge::Left | Edge::Right, DockSize::S) => 23.0,
            (Edge::Left | Edge::Right, DockSize::M) => 30.0,
            (Edge::Left | Edge::Right, DockSize::L) => 37.0,
        }
    }
}

/// Auto-hide: the dock slides away and back
/// ([`kaleo_core::autohide`] decides when).
impl DockController {
    /// Whether the window takes the pointer at the screen point `x`, `y`.
    fn takes_pointer_at(&self, x: i32, y: i32) -> bool {
        let Some(placed) = self.placed else {
            return false;
        };
        let window = self.window_for(&placed);
        match self.hit(&placed) {
            Clip::Whole => window.contains(x, y),
            Clip::Parts(parts) => parts
                .iter()
                .any(|part| part.offset(window.left, window.top).contains(x, y)),
            Clip::Veil => false,
        }
    }

    /// Tells auto-hide what happened and does what it answers.
    fn auto_hide(&mut self, event: Event) {
        if matches!(event, Event::PointerEntered | Event::PointerLeft) {
            // A hold after the pointer comes and goes is a new one.
            self.holding = None;
        }
        match self.autohide.step(event) {
            Action::None => {}
            Action::ArmReveal(timer) => self.arm(timer, false),
            Action::ArmHide(timer) => self.arm(timer, true),
            Action::Reveal(then) => {
                let why = match event {
                    Event::RestCheck { .. } if self.settings.hide == DockHide::InTheWay => {
                        "edge rest or nothing in the way"
                    }
                    Event::RestCheck { .. } => "edge rest",
                    Event::Shortcut => "shortcut",
                    _ => "setting",
                };
                info!("dock: revealed ({why})");
                if matches!(event, Event::RestCheck { .. }) && then.is_some() {
                    // Its web view may sleep: awake for what comes next.
                    info!("dock: Windows said that the pointer is at the edge, the page didn't");
                    crate::memory::used(&self.app);
                }
                // A dock changing edge comes in on its own.
                if self.edge_change.is_none() {
                    self.slide(false);
                }
                if let Some(timer) = then {
                    self.arm(timer, true);
                }
            }
            // It slides away once it is on its new edge.
            Action::Hide if self.edge_change.is_some() => {}
            Action::Hide => self.slide(true),
        }
    }

    /// Starts the watch for a window in the way when the choice is that and
    /// the dock has taken over; ends it for any other choice. Its answers
    /// come back on the main thread as [`Event::Overlap`].
    fn watch_in_the_way(&mut self) {
        let wanted = self.settings.hide == DockHide::InTheWay && self.arrival == Arrival::TookOver;
        if !wanted {
            if self.in_the_way.take().is_some() {
                info!("dock: the in-the-way watch ended");
            }
            return;
        }
        if self.in_the_way.is_some() {
            return;
        }
        let Some(placed) = self.placed else {
            return;
        };
        let app = self.app.clone();
        let notify = move |over: bool| {
            let _ = app.run_on_main_thread(move || {
                with_dock(|dock| dock.auto_hide(Event::Overlap(over)));
            });
        };
        match InTheWay::start(placed.glass, notify) {
            Ok(watch) => {
                info!("dock: the in-the-way watch started");
                self.in_the_way = Some(watch);
            }
            Err(err) => warn!(%err, "dock: no in-the-way watch; the dock stays"),
        }
    }

    /// The hiding choice the menu's row sets: Never if it hides now, else
    /// the user's last choice, which settings.json keeps (KD-068).
    const fn toggled_hide(&self) -> DockHide {
        self.settings.toggled_hide()
    }

    /// Arms a one-shot check: the hide check (`hide`) or the reveal's rest
    /// at the edge. Nothing else wakes while the dock is hidden.
    fn arm(&self, timer: Timer, hide: bool) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(timer.after).await;
            let _ = app.run_on_main_thread(move || {
                with_dock(|dock| {
                    if hide {
                        dock.hide_check(timer.token);
                    } else {
                        dock.rest_check(timer.token);
                    }
                });
            });
        });
    }

    /// The pointer arrived at the edge a moment ago: is it still there?
    fn rest_check(&mut self, token: u64) {
        let (x, y) = kaleo_core::win::popup::pointer();
        let at_edge = self
            .placed
            .is_some_and(|placed| self.window_for(&placed).contains(x, y));
        self.auto_hide(Event::RestCheck { token, at_edge });
    }

    /// The pointer left a moment ago: hide, unless it is back or something
    /// holds the dock.
    fn hide_check(&mut self, token: u64) {
        if !self.autohide.hide_pending(token) {
            return;
        }
        let (x, y) = kaleo_core::win::popup::pointer();
        let over_dock = self.takes_pointer_at(x, y);
        let hold = self.hold();
        if let Some(what) = hold
            && self.holding != hold
        {
            info!("dock: hide held ({what})");
        }
        self.holding = hold;
        self.auto_hide(Event::HideCheck {
            token,
            over_dock,
            held: hold.is_some(),
        });
    }

    /// See [`in_sight`].
    fn in_sight(&self) -> bool {
        self.arrival == Arrival::TookOver && !self.fullscreen && !self.reloading
    }

    /// The dock is there now, not hidden, on its way out or under a
    /// full-screen app: a window can lie behind it. With Hide on Never too,
    /// where only one in full size keeps clear of it (KD-524).
    fn over_the_desk(&self) -> bool {
        self.arrival == Arrival::TookOver && !self.fullscreen && !self.autohide.hidden()
    }

    fn shown(&self, made: Made) -> Option<(Shown, Rect)> {
        if !self.in_sight() {
            return None;
        }
        let placed = self.placed?;
        let still = matches!(self.slide, Slide::Still) && !self.autohide.hidden();
        if !still || self.edge_change.is_some() || self.moving.is_some() || self.raised.lifted {
            return None;
        }
        let window = self.window_for(&placed);
        let raised = self.raised.icons.iter();
        let shown = Shown {
            glass: placed.glass,
            edge: self.edge,
            scale: placed.scale,
            made,
            raised: raised
                .map(|icon| icon.offset(window.left, window.top))
                .collect(),
            open: self.hold().is_some(),
        };
        let shown = if self.raised.on_the_way() {
            shown.on_the_way()?
        } else {
            shown
        };
        Some((shown, placed.monitor))
    }

    /// What keeps the dock on screen now, if anything: something opened
    /// from it, a drag, a gap move, or the keyboard in it.
    fn hold(&self) -> Option<&'static str> {
        if crate::menu::showing() || crate::menu::coming() {
            Some("menu")
        } else if crate::preview::showing() {
            Some("previews")
        } else if crate::flyout::current().is_some() {
            Some("flyout")
        } else if crate::panel::current().is_some() {
            Some("panel")
        } else if self.raised.lifted {
            Some("drag")
        } else if self.moving.is_some() {
            Some("move")
        } else if self.in_front() {
            Some("keyboard")
        } else {
            None
        }
    }

    /// The dock has the keyboard (its shortcut brought it to the front; a
    /// click never does).
    fn in_front(&self) -> bool {
        // SAFETY: takes nothing; only reads which window is in front.
        let front = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        front == self.hwnd
    }

    /// Starts sliding the glass out past the screen edge (`hidden`) or back
    /// in. Out, the window keeps its clip until the glass is gone; in, it
    /// gets it back first, so the glass is seen as it comes.
    fn slide(&mut self, hidden: bool) {
        // Before anything of the dock is back on the screen: a dock that
        // lies over windows reads what is behind it there (KD-404).
        let toned = crate::dock_behind::slides(&self.app, hidden);
        // On the top edge the Island has no edge of its own: it comes
        // with the dock, and goes with it (KD-419).
        crate::island_aside::dock_came(!hidden && self.edge == Edge::Top);
        self.slide_count += 1;
        let token = self.slide_count;
        self.slide = if hidden {
            self.holding = None;
            Slide::Out(token)
        } else {
            Slide::In(token)
        };
        if !hidden {
            crate::tone::dock_comes_in();
        }
        if !hidden && !on_top_once() {
            // Its place may have gone while it was away: it must not come
            // in under a window (KD-405).
            self.keep_on_top(COMES_IN);
        }
        self.apply_reach();
        self.show_shadow();
        if toned {
            // In its new tone for when it is back; it stays away while the
            // glass slides.
            self.redraw_shadow();
        }
        if self.moving.is_none()
            && let Some(placed) = self.placed
        {
            self.publish(&placed, self.window_for(&placed), 0);
        }
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            if !hidden {
                tokio::time::sleep(ALL_BUT_IN).await;
                let _ = app.run_on_main_thread(move || {
                    with_dock(|dock| {
                        if dock.slide == Slide::In(token) {
                            dock.all_but_in = Some(token);
                            dock.show_blur();
                        }
                    });
                });
            }
            tokio::time::sleep(SLIDE_TIMEOUT).await;
            let _ = app.run_on_main_thread(move || {
                with_dock(|dock| dock.end_slide(hidden, Some(token)));
            });
        });
    }

    /// Ends the slide out (`hidden`) or in, when the UI says so (`token`
    /// `None`) or its timeout `token` runs out: hidden, only the strip at
    /// the edge is left; back in, the shadow returns.
    fn end_slide(&mut self, hidden: bool, token: Option<u64>) {
        if hidden && token.is_none() && matches!(self.edge_change, Some(EdgeChange::Moved(_))) {
            // The page has drawn the glass away past the new edge.
            self.arrive(None);
            return;
        }
        let current = match self.slide {
            Slide::Out(current) if hidden => current,
            Slide::In(current) if !hidden => current,
            _ => return,
        };
        if token.is_some_and(|token| token != current) {
            return;
        }
        if token.is_some() {
            warn!(hidden, "the dock UI did not finish its slide in time");
        }
        self.slide = Slide::Still;
        if hidden {
            if let Some(EdgeChange::Leaving(to)) = self.edge_change {
                self.move_to_edge(to);
                return;
            }
            self.apply_reach();
            // Its glass is past the edge: the screen there is what is
            // behind it.
            crate::dock_behind::away();
            info!("dock: hidden");
            if self.fullscreen_watch.hears_windows() {
                // A clear window may be over the screen: its strip is left
                // on top of it, or the edge is dead (KD-405).
                self.keep_on_top("the dock is hidden");
            } else {
                self.look_on_top("the dock is hidden");
            }
        } else {
            if self.edge_change == Some(EdgeChange::Arriving) {
                self.edge_change = None;
                info!(edge = ?self.edge, "dock: on its new edge");
                if let Some(placed) = self.placed {
                    self.publish(&placed, self.window_for(&placed), 0);
                }
                if self.autohide.hidden() {
                    // Hidden while it came: it goes now.
                    self.slide(true);
                    return;
                }
                self.apply_reach();
            }
            self.show_shadow();
        }
    }

    /// Takes the dock to `to` ("Position" in Settings). On screen it slides
    /// off the old edge and in from the new one; otherwise (not shown yet,
    /// hidden, under a full-screen app, mid-move) it is simply placed there,
    /// and a hidden dock comes back on the new edge.
    fn change_edge(&mut self, to: Edge) {
        crate::menu::close_now();
        crate::panel::close_now();
        match self.edge_change {
            Some(EdgeChange::Leaving(_)) => {
                info!(?to, "dock: changing edge, now to another");
                self.edge_change = Some(EdgeChange::Leaving(to));
                return;
            }
            Some(EdgeChange::Moved(_)) => {
                info!(?to, "dock: changing edge, now to another");
                self.edge = to;
                self.place();
                return;
            }
            Some(EdgeChange::Arriving) | None => {}
        }
        let slides = self.arrival == Arrival::TookOver
            && self.placed.is_some()
            && self.moving.is_none()
            && !self.fullscreen
            && !self.autohide.hidden();
        info!(from = ?self.edge, ?to, slides, "dock: changing edge");
        if !slides {
            self.edge_change = None;
            self.edge = to;
            self.place();
            return;
        }
        self.edge_change = Some(EdgeChange::Leaving(to));
        self.slide(true);
    }

    /// The glass is off the old edge: the window goes to `to`, showing
    /// nothing until the page has drawn the glass away past it.
    fn move_to_edge(&mut self, to: Edge) {
        self.own_change();
        self.edge = to;
        self.slide_count += 1;
        let token = self.slide_count;
        self.edge_change = Some(EdgeChange::Moved(token));
        self.place();
        // Nothing of it is drawn there until it slides in.
        crate::dock_behind::away();
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SLIDE_TIMEOUT).await;
            let _ = app.run_on_main_thread(move || with_dock(|dock| dock.arrive(Some(token))));
        });
    }

    /// The window is on the new edge and the glass drawn away past it:
    /// it slides in.
    fn arrive(&mut self, token: Option<u64>) {
        let Some(EdgeChange::Moved(current)) = self.edge_change else {
            return;
        };
        if token.is_some_and(|token| token != current) {
            return;
        }
        if token.is_some() {
            warn!("the dock UI did not say it was ready on its new edge in time");
        }
        self.edge_change = Some(EdgeChange::Arriving);
        self.slide(false);
    }
}

#[cfg(test)]
mod tests {
    use super::{BrowserExtras, SHARED_RENDERER, compose_args};

    #[test]
    fn every_page_shares_one_renderer() {
        let args = compose_args(BrowserExtras::default(), SHARED_RENDERER);
        assert!(args.contains(" --renderer-process-limit=1"), "{args}");
        assert!(args.contains(" --process-per-site"), "{args}");
    }

    #[test]
    fn extra_options_join_the_one_feature_lists() {
        let extra = BrowserExtras {
            off: vec!["A".into()],
            on: vec!["B".into()],
            switches: vec!["--x".into()],
        };
        let args = compose_args(extra, &[]);
        assert!(args.starts_with("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,A --enable-features=NetworkServiceInProcess2,B"), "{args}");
        assert!(args.ends_with(" --x"), "{args}");
        assert!(!args.contains("--process-per-site"), "{args}");
    }
}
