//! The Island (docs: the spec-island-2 branch's docs/island-2.md, Figma
//! "Island 2.0" 729:74138): one glass surface at the top centre of the
//! work area that shows what is live, and opens to its controls when the
//! pointer rests on it.
//!
//! The window is made once the dock is placed and stays warm, hidden, so
//! a live state never waits for a web view. The page says when something
//! is live (`live`); the window shows without taking activation, and
//! hides again once nothing is, or while a full-screen app is in front.
//!
//! The window is larger than the Island (the page draws the surface, its
//! shadow, and the surface grown to its hover level), so it never takes
//! the pointer: it is click-through for good, and whatever a mouse, a
//! finger or a pen does beside the Island reaches the window behind.
//!
//! A sensor the app gives the Island (`watch_pointer`) takes the pointer
//! instead: a window that draws nothing, cut to the visible surface and
//! never to more, on a thread of its own (`kaleo_core::island`). It tells
//! what the pointer does there (`pointer_input`), and the page acts on
//! it. Without a sensor the Island only shows, as it did before it had
//! controls.
//!
//! Nothing here depends on the page or on this thread being awake to give
//! the pointer back, because nothing of ours ever has it beside the
//! surface. A page that starts to load has no surface and is not live
//! until it says so again (`page_left`).

use std::cell::RefCell;
use std::sync::{Mutex, PoisonError};

use kaleo_core::appbar::{Edge, Rect};
use kaleo_core::island::{
    Beside, Choices, Due, HeldBack, Input, Part, Sensor, Surface, TimerAsk, WaitingTimer,
    compact_width, due, has_moved, look_again_after_ms, meeting_link, on_screen, screen_taken,
    spans,
};
use kaleo_core::kept::{Found, KeptFile};
use kaleo_core::win::behind::{self, BehindWatch};
use kaleo_core::win::{apps::shell, popup, screen};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
use tauri_specta::Event;
use tracing::{info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{GlassLook, IslandLook, IslandShown, KeysToIsland};

pub const LABEL: &str = "island";

/// The window, in DIP (src/island/shape.ts keeps the same numbers): room
/// for the full panel (400 wide, up to about 390 tall with everything
/// live) and the glass shadow under it (0 12 32). The page draws the
/// surface at its top centre.
const WIDTH: f64 = 480.0;
const HEIGHT: f64 = 440.0;
/// A closed surface is 44 high (src/island/shape.ts, `COMPACT`); one that
/// is taller is open, or on its way.
const CLOSED_DIP: f64 = 46.0;

#[derive(Default)]
struct State {
    app: Option<AppHandle>,
    hwnd: Option<HWND>,
    /// Where the dock is: the work area, its glass, its edge, the screen
    /// (physical pixels) and the scale.
    area: Option<Beside>,
    live: bool,
    fullscreen: bool,
    /// Held back by the Island's own look at the screen (KD-211).
    held_back: HeldBack,
    shown: bool,
    /// The window on screen, in physical pixels: left, top, width, height.
    frame: Option<(i32, i32, i32, i32)>,
    /// The surface's parts as the page last gave them (physical pixels
    /// from the window's top left).
    parts: Vec<Part>,
    /// What the sensor covers.
    surface: Surface,
    /// Takes the pointer on the surface, and tells what it does there.
    sensor: Option<Box<dyn Sensor>>,
    /// The panel is open and Windows gave the Island the keyboard for it.
    keys: Keys,
    /// Tells the page the Island lost the keyboard while its panel was
    /// open: a click elsewhere.
    #[allow(
        dead_code,
        reason = "read by on_deactivate once the lead gives the page a way to open the panel (docs/island-panel.md)"
    )]
    closed: Option<fn(&AppHandle)>,
    /// Whether anything of the Island is moving, as the page last said.
    pace: Pace,
    /// The surface across and down the screen, as last logged.
    spans: Vec<(i32, i32)>,
    rows: (i32, i32),
    /// The look the page was last told: the tone of what is behind the
    /// Island, and whether that patch is mixed enough to need the guard
    /// fill. The Island sits over other programs' windows, not over the
    /// wallpaper, so the dock's tone is not its own.
    look: Told,
    /// How many looks were told: a wait for an older one is over.
    told: u32,
    /// Tells when the window under the Island changes, while it shows.
    behind: Option<BehindWatch>,
    /// F6 asked for the Island while it was away for a window under it:
    /// the keyboard goes in once it shows (KD-419).
    asked: Asked,
}

/// The look the page was last told, and whether it has drawn it: the
/// window shows once it has.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Told {
    /// The page knows no look yet.
    #[default]
    Nothing,
    /// Told, not drawn yet.
    Waiting(GlassLook),
    Drawn(GlassLook),
    /// Drawn, and the window has been hidden since: what the page shows
    /// of time is as old as that hide ([`draw_afresh`]).
    Old(GlassLook),
}

impl Told {
    fn look(self) -> Option<GlassLook> {
        match self {
            Self::Nothing => None,
            Self::Waiting(look) | Self::Drawn(look) | Self::Old(look) => Some(look),
        }
    }

    /// The window was hidden: what is drawn grows old from here on.
    fn hidden(self) -> Self {
        match self {
            Self::Drawn(look) => Self::Old(look),
            other => other,
        }
    }
}

/// How long the window waits for the page to draw a new look before it
/// shows anyway: a page that is slow must not keep a live state away.
const LOOK_WAIT: std::time::Duration = std::time::Duration::from_millis(300);
/// What is behind is read this far under the surface while it shows, and
/// this deep (about one cell of Windows' blur), in DIP: the nearest place
/// the Island itself does not cover.
const UNDER_GAP: f64 = 6.0;
const UNDER_DEPTH: f64 = 16.0;

/// Whether anything of the Island is moving.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Pace {
    /// On its way from one shape to another.
    #[default]
    Moving,
    /// Drawn where it rests.
    Resting,
}

/// Whether the keyboard is owed to the Island once it shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Asked {
    #[default]
    No,
    /// F6 asked while it was away.
    ByKeys,
}

/// Who has the keyboard while the panel is open.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Keys {
    /// Not the Island: no panel, or Windows refused.
    #[default]
    Elsewhere,
    /// The Island, for its panel.
    Panel,
}

/// What the sensor's thread needs to tell the page: read there, written
/// here. Held only to copy in or out, never across a call.
#[derive(Default)]
struct Relay {
    app: Option<AppHandle>,
    /// The window's top left on screen, in physical pixels.
    origin: (i32, i32),
    /// Where the pointer was when the Island came, and the scale, until it
    /// has moved from there ([`came_to_it`]).
    came_to: Option<((i32, i32), f64)>,
    /// Tells the page what the pointer did, in physical pixels from the
    /// window's top left.
    tell: Option<fn(&AppHandle, Input)>,
}

static RELAY: Mutex<Relay> = Mutex::new(Relay {
    app: None,
    origin: (0, 0),
    came_to: None,
    tell: None,
});

fn relay<T>(work: impl FnOnce(&mut Relay) -> T) -> T {
    work(&mut RELAY.lock().unwrap_or_else(PoisonError::into_inner))
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| cell.try_borrow_mut().ok().map(|mut state| work(&mut state)))
}

/// Where the Island is beside the dock; none before the dock is placed.
pub fn beside() -> Option<Beside> {
    with(|state| state.area).flatten()
}

/// How wide the compact Island rests now, in DIP; none while it does not
/// (`island_aside` keeps the last).
pub fn width() -> Option<f64> {
    with(|state| compact_width(&state.spans, state.rows, state.area?.scale)).flatten()
}

/// The strip at the top edge of the Island's screen, or none with the
/// dock on that edge.
pub fn edge_strip() -> Option<Rect> {
    with(|state| state.area?.edge_strip()).flatten()
}

/// The Island's window, as a number; 0 before it is made.
pub fn window() -> isize {
    with(|state| state.hwnd.map_or(0, |hwnd| hwnd.0 as isize)).unwrap_or(0)
}

/// Keeps the app's handle; the window comes once the dock is placed.
pub fn start(app: &AppHandle) {
    crate::island_aside::start(app);
    with(|state| state.app = Some(app.clone()));
    relay(|relay| relay.app = Some(app.clone()));
    let file = taskbar_guard::paths::data_dir().join("island.json");
    // Missing, held and damaged are three answers (KD-101): only a
    // missing file is the user having chosen nothing.
    let read = kaleo_core::patient::read_at_start(&file);
    let (kept, read) = KeptFile::open(file, read, Choices::parse);
    let choices = read.unwrap_or_default();
    info!(next_event = choices.next_event, found = ?kept.found(), "island: choices loaded");
    match kept.found() {
        Found::Held => {
            warn!("island: island.json is held by another program; left alone for this run");
            crate::not_read::tell(crate::not_read::File::Switches);
        }
        Found::Damaged => {
            warn!("island: island.json is damaged; kept aside when the next choice is saved");
        }
        // Only a file read value by value is ever partly understood; the
        // Island's is read whole.
        Found::Missing | Found::Read | Found::Partly => {}
    }
    *choices_lock() = Some(Saved { kept, choices });
    // The calendar is read for the Island only while its Next event is
    // on (and a link is set, which the reader knows), and not while the
    // Island is off.
    calendar_needed();
}

/// Tells the calendar whether the Island needs it: its Next event is on,
/// and the Island is not off. Nothing before the choices are read.
pub fn calendar_needed() {
    let on = choices_lock()
        .as_ref()
        .map(|saved| saved.choices.next_event);
    if let Some(on) = on {
        crate::calendar::needed(
            crate::calendar::For::Island,
            crate::island_aside::mode().needs_calendar(on),
        );
    }
}

static TIMER: Mutex<WaitingTimer> = Mutex::new(WaitingTimer::new());

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// A Scene that starts with a timer came on (Focus and Create): the
/// Island starts it (src/island/startTimer.ts). Call this where the Scene
/// comes on, by hand or by itself, also as the app starts: the ask is
/// kept until the Island's page has taken it once, so one made before
/// the page has loaded is not lost. `focus_widget` is the id of the
/// Scene's Focus widget, `None` when the user took it off. Any thread.
pub fn start_timer(app: &AppHandle, minutes: u32, focus_widget: Option<u32>) {
    TIMER.lock().unwrap_or_else(PoisonError::into_inner).ask(
        TimerAsk {
            minutes,
            focus_widget,
        },
        now_ms(),
    );
    info!(
        minutes,
        widget = focus_widget.is_some(),
        "island: a Scene asks for its timer"
    );
    // The page takes the ask itself (`take_timer`), when it is told and
    // when it loads; a page that is not there yet hears nothing here.
    let told = crate::ipc::IslandStartTimer {
        minutes,
        focus_widget,
    };
    if let Err(err) = told.emit(app) {
        warn!(%err, "island: the page was not told of the Scene's timer; it takes it when it loads");
    }
}

/// Do Not Disturb has another end, or none any more: the Island's page
/// hears it, and writes "Until 21:49" where it wrote "Until you turn it
/// off" (KD-262). From any thread.
pub fn quiet_end_changed() {
    let Some(app) = relay(|relay| relay.app.clone()) else {
        return;
    };
    let until = crate::moments::quiet_until_ms();
    #[allow(clippy::cast_precision_loss, reason = "a date in ms is far below 2^53")]
    let told = crate::ipc::IslandQuietUntil(until.map(|at| at as f64));
    if let Err(err) = told.emit(&app) {
        warn!(%err, "island: the page was not told when Do Not Disturb ends; it asks when it shows it");
    }
}

/// The Island's page takes the Scene's ask, if one waits: once.
pub fn take_timer() -> Option<TimerAsk> {
    TIMER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take(now_ms())
}

/// The Island's choices and the file they are kept in.
struct Saved {
    kept: KeptFile,
    choices: Choices,
}

static CHOICES: Mutex<Option<Saved>> = Mutex::new(None);

fn choices_lock() -> std::sync::MutexGuard<'static, Option<Saved>> {
    CHOICES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the Island shows the next event: the user's switch in
/// Settings, on unless they turned it off.
pub fn next_event() -> bool {
    choices_lock()
        .as_ref()
        .map_or_else(Choices::default, |saved| saved.choices)
        .next_event
}

/// The user switched "Next event on the Island". Kept, and the calendar
/// is told: with it off the Island no longer needs the calendar read.
/// True when it changed.
pub fn set_next_event(on: bool) -> bool {
    {
        let mut guard = choices_lock();
        let Some(saved) = guard.as_mut() else {
            return false;
        };
        if saved.choices.next_event == on {
            return false;
        }
        saved.choices.next_event = on;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
        match saved.kept.save(&saved.choices.to_json(), now) {
            kaleo_core::kept::Saved::Written => {}
            kaleo_core::kept::Saved::WrittenBeside(_) => {
                info!(
                    "island: the damaged island.json was kept aside as a copy; a new one is written"
                );
            }
            // Held at the start: what this run shows isn't what the user
            // had, so it never goes into their file.
            kaleo_core::kept::Saved::LeftAlone => {
                warn!(
                    "island: the choice is kept until the dock quits; island.json was held at the start"
                );
            }
            kaleo_core::kept::Saved::NotWritten(err) => {
                warn!(%err, "island: the choice was not saved; kept until the dock quits");
            }
        }
    }
    info!(next_event = on, "island: Next event switched");
    calendar_needed();
    true
}

/// The work area is `area` now, and the dock rests with its glass at
/// `glass` on `edge` of `monitor`: the Island goes to the top centre
/// (`kaleo_core::island::Beside`; primary screen only, v1), made the
/// first time. `glass` is the dock's resting place, also while a dock
/// that hides itself is out of sight.
pub fn area_changed(area: Rect, glass: Rect, edge: Edge, monitor: Rect, scale: f64) {
    let Some((app, made)) = with(|state| {
        state.area = Some(Beside {
            area,
            glass,
            edge,
            monitor,
            scale,
        });
        state.app.clone().map(|app| (app, state.hwnd.is_some()))
    })
    .flatten() else {
        return;
    };
    if made {
        place(&app);
    } else {
        let handle = app.clone();
        // Called from the dock's place, which can run inside another web
        // view's making (Explorer restarting while the popups are made):
        // never make the window there.
        crate::surfaces::on_main_when_free(&app, move || {
            if !with(|state| state.hwnd.is_some()).unwrap_or(true) {
                create(&handle);
            }
        });
    }
}

#[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn px(dip: f64, scale: f64) -> i32 {
    (dip * scale).round() as i32
}

fn place(app: &AppHandle) {
    let Some(Some(beside)) = with(|state| state.area) else {
        return;
    };
    let scale = beside.scale;
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let width = px(WIDTH, scale);
    let height = px(HEIGHT, scale);
    let x = beside.window_left(width);
    let size = PhysicalSize::new(
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    );
    if let Err(err) = window.set_size(size) {
        warn!(%err, "island: not sized");
    }
    // 16 below the area's top, or 12 below a dock on the top edge.
    let y = beside.pill_top();
    if let Err(err) = window.set_position(PhysicalPosition::new(x, y)) {
        warn!(%err, "island: not placed");
    }
    relay(|relay| relay.origin = (x, y));
    // The sensor lies over the window. A window that only moved draws
    // what it drew; one that changed size (another scale) says again what
    // it draws, and nothing is covered until it has.
    let resized = with(|state| {
        let resized = state
            .frame
            .is_some_and(|(_, _, w, h)| (w, h) != (width, height));
        state.frame = Some((x, y, width, height));
        if resized {
            state.parts.clear();
            state.surface.reset();
        }
        let frame = Rect {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let behind = state.hwnd.map_or(0, |hwnd| hwnd.0 as isize);
        if let Some(sensor) = state.sensor.as_mut() {
            sensor.place(frame, behind);
        }
        resized
    });
    // Moving the window does not change whether the surface rests.
    cover(with(|state| state.pace) == Some(Pace::Resting));
    // Where a window is under it has moved with it.
    crate::island_aside::placed();
    if resized == Some(true)
        && let Some(shown) = with(|state| state.shown)
        && let Err(err) = IslandShown(shown).emit_to(app, LABEL)
    {
        warn!(%err, "island: the page was not asked for its surface again");
    }
}

/// Has the sensor cover what the page last said, where the window is now.
/// `resting`: the surface is drawn where it rests, so its place is logged.
fn cover(resting: bool) {
    let moved = with(|state| {
        // The surface came to rest somewhere new while it shows.
        let mut moved = false;
        let Some((left, top, width, height)) = state.frame else {
            return moved;
        };
        let on = on_screen(&state.parts, left, top, width, height);
        // Where the surface rests on screen, said when it changes (a new
        // state or level, a split, a merge), not at each step of the way
        // there: rare, and what CI aims by.
        let across = spans(&on);
        let rows = (
            on.iter().map(|part| part.top).min().unwrap_or(0),
            on.iter().map(|part| part.bottom).max().unwrap_or(0),
        );
        if resting && (across.as_slice(), rows) != (state.spans.as_slice(), state.rows) {
            info!(spans = ?across, top = rows.0, bottom = rows.1, "island: surface");
            state.spans = across;
            state.rows = rows;
            moved = state.shown;
        }
        // Once as a morph starts, once (above, or here) as it ends.
        let pace = if resting { Pace::Resting } else { Pace::Moving };
        if pace != state.pace {
            state.pace = pace;
            match pace {
                Pace::Resting => info!("island: surface at rest"),
                Pace::Moving => info!("island: surface on its way"),
            }
        }
        let parts = state.surface.shape(on).to_vec();
        if let Some(sensor) = state.sensor.as_mut() {
            sensor.cover(&parts);
        }
        moved
    });
    // What is behind it there may be something else: read again, and
    // follow the window that is under it now.
    if moved == Some(true) {
        look_again(true);
        watch_behind();
        // And the compact surface may be wider or narrower than it was.
        crate::island_aside::placed();
    }
}

/// The app's sensor for the Island's pointer, and how the page is told
/// what the pointer did on the surface (`tell`: in physical pixels from
/// the window's top left). Called once at start-up, before the window is
/// made.
#[allow(
    dead_code,
    reason = "called by the app's start-up, which the lead adds (docs/island-hover.md)"
)]
pub fn watch_pointer(sensor: Box<dyn Sensor>, tell: fn(&AppHandle, Input)) {
    with(|state| state.sensor = Some(sensor));
    relay(|relay| relay.tell = Some(tell));
}

/// The sensor says what the pointer did on the surface (screen pixels).
/// Called on the sensor's own thread: it reads only what `RELAY` holds
/// and never waits on this file's thread. The page is told, in pixels
/// from its window's top left.
#[allow(
    dead_code,
    reason = "called by the app's start-up, which the lead adds (docs/island-hover.md)"
)]
pub fn pointer_input(input: Input) {
    let Some((app, tell, (left, top))) =
        relay(|relay| Some((relay.app.clone()?, relay.tell?, relay.origin)))
    else {
        return;
    };
    let within = |at: (i32, i32)| (at.0 - left, at.1 - top);
    let came = came_to_it(input);
    if came == Came::Still {
        return;
    }
    if let (Came::Pressed, Input::Press { at, touch, .. }) = (came, input) {
        // The page has heard of no pointer yet: first where it is.
        let at = within(at);
        tell(&app, Input::Move { at, touch });
    }
    let input = match input {
        Input::Move { at, touch } => Input::Move {
            at: within(at),
            touch,
        },
        Input::Press { button, at, touch } => Input::Press {
            button,
            at: within(at),
            touch,
        },
        Input::Release { button, at, touch } => Input::Release {
            button,
            at: within(at),
            touch,
        },
        Input::Wheel {
            at,
            delta,
            horizontal,
        } => Input::Wheel {
            at: within(at),
            delta,
            horizontal,
        },
        Input::Leave => Input::Leave,
    };
    tell(&app, input);
}

/// What the pointer is to an Island that came to where it already was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Came {
    /// It has not moved since: it is not on the Island.
    Still,
    /// Its first word is a press, which is meant for what is seen there.
    Pressed,
    /// It moved, or was not there: as ever.
    Moved,
}

/// A pointer that only lies where the Island came is not on it until it has
/// moved by `CAME_UNDER_DIP`: it neither holds the Island nor opens it, and
/// its wheel does not turn the volume. Else a hand resting on a browser's
/// tab would keep the Island there for good.
fn came_to_it(input: Input) -> Came {
    relay(|relay| {
        let Some((from, scale)) = relay.came_to else {
            return Came::Moved;
        };
        let came = match input {
            Input::Move { at, touch: false } if !has_moved(from, at, scale) => Came::Still,
            Input::Leave | Input::Wheel { .. } => Came::Still,
            Input::Press { .. } => Came::Pressed,
            Input::Move { .. } | Input::Release { .. } => Came::Moved,
        };
        if came != Came::Still {
            relay.came_to = None;
        }
        came
    })
}

/// The Island comes now: where the pointer is as it does.
fn comes() {
    let scale = with(|state| state.area.map(|area| area.scale)).flatten();
    relay(|relay| relay.came_to = Some((popup::pointer(), scale.unwrap_or(1.0))));
}

/// The page's word: the pointer may be taken on `parts` (physical pixels
/// from the window's top left; none while nothing shows). The page gives
/// only what it draws now and will still draw once it has settled;
/// `resting` once it has.
#[allow(
    dead_code,
    reason = "called by the island_hit command, which the lead adds (docs/island-hover.md)"
)]
pub fn hit(parts: Vec<Part>, resting: bool) {
    // Also one that comes back before its window was hidden.
    let first = with(|state| {
        let first = state.parts.is_empty() && !parts.is_empty();
        state.parts = parts;
        first
    });
    if first == Some(true) {
        comes();
    }
    cover(resting);
}

/// The measurement build makes the Island's page hang: its script runs a
/// loop for `BENCH_HANG_MS`, so it draws nothing, hears nothing and says
/// nothing meanwhile. CI then checks that a press beside the Island still
/// reaches the window behind (scripts/ci/island-pointer.ps1): nothing of
/// the Island's is there to take it.
#[cfg(feature = "bench")]
pub fn bench_hang(app: &AppHandle) {
    /// How long the page hangs.
    const BENCH_HANG_MS: u32 = 30_000;
    info!(ms = BENCH_HANG_MS, "island: bench, the page hangs");
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let script =
        format!("{{ const end = Date.now() + {BENCH_HANG_MS}; while (Date.now() < end) {{}} }}");
    if let Err(err) = window.eval(&script) {
        warn!(%err, "island: bench, the page was not hung");
    }
}

/// The measurement build makes this thread, the app's own, sleep for
/// `BENCH_FREEZE_MS`: no window of the app answers meanwhile. CI then
/// checks that a press beside the Island still reaches the window behind,
/// and that the sensor still takes the pointer on the surface.
#[cfg(feature = "bench")]
pub fn bench_freeze() {
    /// How long the app's own thread sleeps.
    const BENCH_FREEZE_MS: u64 = 5_000;
    info!(
        ms = BENCH_FREEZE_MS,
        "island: bench, the app's own thread sleeps"
    );
    std::thread::sleep(std::time::Duration::from_millis(BENCH_FREEZE_MS));
    info!("island: bench, the app's own thread is back");
}

/// The page began to load: at start, or again after a recycle sent it
/// away. What it drew is gone, so the window has no surface, nothing takes
/// the pointer and it is not live until the new page says so.
fn page_left() {
    with(|state| {
        state.parts.clear();
        state.surface.reset();
        // The new page's surface is said again, even if it is the same.
        state.spans.clear();
        state.rows = (0, 0);
        // And its look is told again: the new page knows none.
        state.look = Told::Nothing;
        if let Some(sensor) = state.sensor.as_mut() {
            sensor.cover(&[]);
        }
    });
    live(false);
}

/// The Next event's Join: opens a meeting's link in the default browser
/// or app. Anything but a plain `https://` address is refused.
#[allow(
    dead_code,
    reason = "called by the island_open_link command, which the lead adds (docs/island-hover.md)"
)]
pub fn open_link(link: &str) {
    let Some(link) = meeting_link(link).map(str::to_owned) else {
        // The link itself stays out of the log: it can hold a meeting's key.
        warn!("island: a link that is not a plain https address was not opened");
        return;
    };
    // Off the calling thread: the shell can take a moment.
    std::thread::spawn(move || {
        if let Err(err) = shell::open(&link, None, false) {
            warn!(%err, "island: the meeting link was not opened");
        }
    });
}

fn create(app: &AppHandle) {
    let builder =
        crate::surfaces::builder(app, LABEL, "index.html?view=island", "Kaleo Dock Island")
            .on_page_load(|window, payload| {
                if payload.event() == PageLoadEvent::Started {
                    // On the main thread, where the Island's state lives.
                    let _ = window.app_handle().run_on_main_thread(page_left);
                }
            });
    let built = crate::surfaces::build(builder);
    let (window, hwnd) = match built {
        Ok(built) => built,
        Err(err) => {
            warn!(%err, "island: no window, so no Island");
            return;
        }
    };
    // For good: the window never takes the pointer (the sensor does, on
    // the surface only).
    if let Err(err) = window.set_ignore_cursor_events(true) {
        warn!(%err, "island: clicks may stop on the Island");
    }
    crate::memory::match_level(app, &window);
    // A click elsewhere while the panel has the keyboard closes it.
    if !popup::watch_deactivate(hwnd, on_deactivate) {
        warn!("island: a click elsewhere won't close the panel");
    }
    with(|state| state.hwnd = Some(hwnd));
    place(app);
    info!("island: window made, warm and hidden");
    refresh();
}

/// How the page is told that the panel lost the keyboard. Called once at
/// start-up.
#[allow(
    dead_code,
    reason = "called by the app's start-up, which the lead adds (docs/island-panel.md)"
)]
pub fn watch_panel(closed: fn(&AppHandle)) {
    with(|state| state.closed = Some(closed));
}

/// The page opened its full panel (`true`) or closed it. Open, the Island
/// takes the keyboard, so Esc and the arrow keys reach it and a click
/// elsewhere can close it; returns whether Windows agreed. Closed, the
/// keyboard goes back to the window that had it.
#[allow(
    dead_code,
    reason = "called by the island_panel command, which the lead adds (docs/island-panel.md)"
)]
pub fn panel(open: bool) -> bool {
    if open {
        let took = take();
        info!(took, "island: panel opened");
        took
    } else {
        // Only if the Island still has it: after a click elsewhere the
        // keyboard is already where the user put it.
        let had = with(|state| std::mem::take(&mut state.keys)) == Some(Keys::Panel);
        if had {
            crate::apps::return_keyboard();
        }
        info!(had, "island: panel closed");
        false
    }
}

/// Brings the keyboard to the Island; returns whether Windows agreed.
fn take() -> bool {
    let Some(Some(hwnd)) = with(|state| state.hwnd) else {
        return false;
    };
    let took = popup::take_foreground(hwnd);
    with(|state| {
        state.keys = if took { Keys::Panel } else { Keys::Elsewhere };
    });
    took
}

/// Whether F6 can go to the Island: it is on screen, or away for a window
/// under it with something live, where F6 brings it (KD-419).
pub fn in_sight() -> bool {
    let made = with(|state| state.hwnd.is_some()).unwrap_or(false);
    let shown = with(|state| state.shown).unwrap_or(false);
    made && (shown || crate::island_aside::can_be_brought())
}

/// F6 brought the keyboard here. It goes back as the panel's does: with
/// Esc, or when the Island hides. Returns whether Windows agreed.
pub fn take_keys(app: &AppHandle) -> bool {
    // Away for a window under it: F6 brings it, and the keyboard goes in
    // once it shows.
    if with(|state| state.shown) != Some(true) {
        let brought = crate::island_aside::keys(true);
        with(|state| state.asked = if brought { Asked::ByKeys } else { Asked::No });
        info!(brought, "island: F6 asks for it while it is away");
        return brought;
    }
    give_keys(app)
}

fn give_keys(app: &AppHandle) -> bool {
    // The panel stays shut, and the log says so: CI tells an open one by
    // its line.
    let took = take();
    info!(took, "island: keyboard here by F6");
    if !took {
        return false;
    }
    let Some(window) = app.get_webview_window(LABEL) else {
        return false;
    };
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "island: the page could not take the keyboard");
    }
    if let Err(err) = KeysToIsland.emit_to(app, LABEL) {
        warn!(%err, "island: the page was not told of the keyboard");
    }
    true
}

/// The Island's window stopped being the active one. With the panel open
/// that is a click elsewhere: the page closes it.
fn on_deactivate(_hwnd: HWND) {
    // The keyboard has left an Island that F6 brought: it goes again.
    crate::island_aside::keys(false);
    let Some(Some((app, closed))) = with(|state| {
        if std::mem::take(&mut state.keys) != Keys::Panel {
            return None;
        }
        Some((state.app.clone()?, state.closed?))
    }) else {
        return;
    };
    closed(&app);
}

/// The page has a live state to show (`true`, once it is drawn) or has
/// finished closing (`false`).
pub fn live(live: bool) {
    with(|state| state.live = live);
    refresh();
}

/// A full-screen app came to the front (`true`) or left it.
pub fn fullscreen(open: bool) {
    with(|state| state.fullscreen = open);
    refresh();
}

/// Where what is behind the Island is read, in physical pixels, and the
/// scale. Hidden, it is the surface's own place: nothing of the Island is
/// there. Shown, it is a strip just under the surface, which the Island
/// does not cover (its shadow falls there, and darkens a light window a
/// little: not enough to change which ink is read).
fn behind_rect(state: &State, shown: bool) -> Option<(Rect, f64)> {
    let scale = state.area?.scale;
    let (left, top, width, _) = state.frame?;
    let (across, rows) = match (state.spans.first(), state.spans.last()) {
        (Some(first), Some(last)) => ((first.0, last.1), state.rows),
        // Nothing drawn yet: where the compact pill rests.
        _ => (
            (
                left + width / 2 - px(100.0, scale),
                left + width / 2 + px(100.0, scale),
            ),
            (top + px(16.0, scale), top + px(60.0, scale)),
        ),
    };
    let rect = if shown {
        let under = rows.1 + px(UNDER_GAP, scale);
        Rect {
            left: across.0,
            top: under,
            right: across.1,
            bottom: under + px(UNDER_DEPTH, scale),
        }
    } else {
        Rect {
            left: across.0,
            top: rows.0,
            right: across.1,
            bottom: rows.1,
        }
    };
    Some((rect, scale))
}

/// The wallpaper's own colours behind the closed Island in Clear or Prism
/// where no window is under it: it stays clear there, and takes neither its
/// tone nor its glass from the names of the desktop's icons (KD-443). Where
/// the wallpaper isn't known, what the screen shows there. `None` anywhere
/// else: open, over a window, in Frost or Solid.
fn on_desktop(scale: f64) -> Option<Vec<kaleo_core::tone::Linear>> {
    use kaleo_core::glass::GlassStyle;

    if !matches!(
        crate::glass::settings().style,
        GlassStyle::Clear | GlassStyle::Prism
    ) {
        return None;
    }
    let (place, shown) = with(|state| Some((behind_rect(state, false)?.0, state.shown)))??;
    if place.height() > px(CLOSED_DIP, scale) || behind::under(place).is_some() {
        return None;
    }
    crate::glass::wallpaper_in(place).or_else(|| {
        // Shown, the Island itself is there.
        let seen = !shown;
        Some(if seen {
            screen::cells_in(place, crate::tone::cell(scale))
        } else {
            Vec::new()
        })
    })
}

/// Reads what is behind the Island and, if its look changed, tells the
/// page. Returns whether it changed. `shown`: the window is on screen.
fn look_again(shown: bool) -> bool {
    let Some(Some((rect, scale))) = with(|state| behind_rect(state, shown)) else {
        return false;
    };
    let look = match on_desktop(scale) {
        Some(cells) => crate::tone::look_on_desktop(cells, "island"),
        None => crate::tone::look_behind(rect, scale, "island"),
    };
    let Some(Some(app)) = with(|state| {
        if state.look.look() == Some(look) {
            return None;
        }
        state.look = Told::Waiting(look);
        state.told = state.told.wrapping_add(1);
        state.app.clone()
    }) else {
        return false;
    };
    info!(dark = look.dark, guard = look.guard, shown, "island: look");
    if let Err(err) = IslandLook(look).emit_to(&app, LABEL) {
        warn!(%err, "island: the page was not told its look");
    }
    true
}

/// Tells the page the look it already has once more, for a show that is
/// coming, and has the show wait for the page's word as for a new look.
///
/// While the window is hidden nothing on the page moves: a timer's time
/// is as old as the hide. The window was shown first and the page told
/// after, so a timer came back reading 19:03 where 16:30 was left, and
/// jumped a second later (KD-335). The page reads the time again when it
/// is told a look, and says "drawn" after the frame that carries both.
///
/// Once for each show: whether it asked now. Not where the page is
/// already asked ([`look_again`] has just told it a new look), nor where
/// it has drawn since the window was last hidden.
fn draw_afresh() -> bool {
    let Some(Some((app, look))) = with(|state| {
        let Told::Old(look) = state.look else {
            return None;
        };
        let app = state.app.clone()?;
        state.look = Told::Waiting(look);
        state.told = state.told.wrapping_add(1);
        Some((app, look))
    }) else {
        return false;
    };
    if let Err(err) = IslandLook(look).emit_to(&app, LABEL) {
        warn!(%err, "island: the page was not asked to draw afresh");
    }
    true
}

/// The page has drawn with the look it was last told: a show that waited
/// for it goes on.
pub fn look_drawn() {
    with(|state| {
        if let Told::Waiting(look) = state.look {
            state.look = Told::Drawn(look);
        }
    });
    refresh();
}

/// Follows the window under the Island while it shows: when that one
/// changes, what is behind is read again.
fn watch_behind() {
    let Some(Some((place, app))) = with(|state| {
        let (place, _) = behind_rect(state, false)?;
        if let Some(watch) = state.behind.as_ref() {
            watch.set_place(place);
            return None;
        }
        Some((place, state.app.clone()?))
    }) else {
        return;
    };
    let watch = BehindWatch::start(
        place,
        Box::new(move || {
            // On the main thread, where the Island's state lives.
            let _ = app.run_on_main_thread(|| {
                if with(|state| state.shown) == Some(true) {
                    look_again(true);
                }
            });
        }),
    );
    with(|state| state.behind = watch);
}

/// Whether an app has the screen `hwnd` is on, for the Island's and a
/// toast's own look: an app's window fills that screen, or, with one
/// screen only, Windows says full screen ([`screen_taken`]). Windows'
/// word is for the whole PC, so with several screens a film on another
/// one would keep them away from this one (round 2B).
pub(crate) fn app_fills_screen_of(hwnd: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

    let Some(screen) = kaleo_core::win::monitor::bounds_for(hwnd) else {
        return false;
    };
    let seen = kaleo_core::win::cover::fullscreen_on(screen);
    // SAFETY: a plain read of how many screens there are.
    let screens = u32::try_from(unsafe { GetSystemMetrics(SM_CMONITORS) }).unwrap_or(0);
    screen_taken(screens, seen.shell, seen.window)
}

/// An app fills the screen and the dock said nothing of it, so nobody
/// will say when it has gone: the Island stays away and looks again in a
/// moment, one look at a time.
fn look_for_room() {
    let Some(Some((app, looks))) = with(|state| {
        let looks = state.held_back.filled()?;
        Some((state.app.clone()?, looks))
    }) else {
        return;
    };
    if HeldBack::first(looks) {
        info!("island: an app fills the screen and the dock heard of none; the Island waits");
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(look_again_after_ms(looks)));
        let _ = app.run_on_main_thread(|| {
            with(|state| state.held_back.looked());
            refresh();
        });
    });
}

/// Shows the window while something is live and no full-screen app is in
/// front; hides it otherwise. Before it shows, what is behind is read (the
/// window is hidden, so nothing of the Island is in it), and if that gives
/// a look the page has not drawn, the page draws it first: the Island
/// never shows in one tone and turns to another.
fn refresh() {
    let Some(Some((hwnd, live, fullscreen, shown))) =
        with(|state| Some((state.hwnd?, state.live, state.fullscreen, state.shown)))
    else {
        return;
    };
    // Before the Island comes up it looks at the screen itself where the
    // dock heard of no full-screen app: nothing of Kaleo's over a game
    // (KD-211).
    if live && !shown && due(fullscreen, || app_fills_screen_of(hwnd)) == Due::LookAgain {
        look_for_room();
        return;
    }
    with(|state| state.held_back.free());
    let show = live && !fullscreen;
    if show == shown {
        return;
    }
    if show {
        // Before every show, not only for a new look: see `draw_afresh`.
        let asked = look_again(false) || draw_afresh();
        let drawn =
            with(|state| matches!(state.look, Told::Drawn(_) | Told::Old(_))).unwrap_or(true);
        if asked || !drawn {
            // Shown anyway after a moment: a slow page must not keep a
            // live state away.
            if let Some(Some((app, told))) = with(|state| Some((state.app.clone()?, state.told))) {
                std::thread::spawn(move || {
                    std::thread::sleep(LOOK_WAIT);
                    let _ = app.run_on_main_thread(move || {
                        let waiting = with(|state| {
                            state.told == told && matches!(state.look, Told::Waiting(_))
                        }) == Some(true);
                        if waiting {
                            info!("island: shown without the page's word on its look");
                            look_drawn();
                        }
                    });
                });
            }
            return;
        }
    }
    with(|state| state.shown = show);
    if show {
        comes();
        popup::show(hwnd);
        info!("island: shown");
        watch_behind();
        // Its surface may have come to rest before its window showed.
        crate::island_aside::placed();
    } else {
        // F6's ask is over with the Island it asked for.
        if with(|state| std::mem::take(&mut state.asked)) == Some(Asked::ByKeys) {
            crate::island_aside::keys(false);
        }
        popup::hide(hwnd);
        info!("island: hidden");
        // Nothing is behind a window that is not there.
        drop(with(|state| state.behind.take()));
        // And what the page has drawn grows old from here on.
        with(|state| state.look = state.look.hidden());
    }
    let Some(Some(app)) = with(|state| state.app.clone()) else {
        return;
    };
    // Hidden, nothing takes the pointer, and the keyboard goes back if
    // the panel had it.
    if !show && with(|state| std::mem::take(&mut state.keys)) == Some(Keys::Panel) {
        crate::apps::return_keyboard();
    }
    with(|state| {
        let parts = state.surface.shown(show).to_vec();
        if let Some(sensor) = state.sensor.as_mut() {
            sensor.cover(&parts);
        }
    });
    if let Err(err) = IslandShown(show).emit_to(&app, LABEL) {
        warn!(%err, "island: the page was not told it shows");
    }
    // F6 asked for it while it was away: now the keyboard can go in.
    if show && with(|state| std::mem::take(&mut state.asked)) == Some(Asked::ByKeys) {
        give_keys(&app);
    }
}
