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
//! shadow, and the surface grown to its hover level), so it lets the
//! pointer through: a click beside the Island must never land on nothing.
//! Only while the pointer is on the surface itself does the window take
//! it. `kaleo_core::island` holds that rule; a sensor the app gives the
//! Island (`watch_pointer`) watches the surface meanwhile. Without one
//! the Island only shows, as it did before it had controls.
//!
//! The window never keeps the pointer on the page's word alone, because a
//! page can hang, and a recycle reloads it on purpose. Three things hold
//! without the page: every event is checked against where the pointer
//! really is (`popup::pointer`); while the window takes the pointer, the
//! sensor guards the rest of the window and hands the pointer back the
//! moment it comes there; and a page that starts to load has no surface
//! and is not live until it says so again (`page_left`).

use std::cell::RefCell;

use kaleo_core::appbar::Rect;
use kaleo_core::island::{Hold, Part, Pointer, Sensed, Sensor, meeting_link, on_screen, spans};
use kaleo_core::win::{apps::shell, monitor, popup};
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
use tauri_specta::Event;
use tracing::{info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::IslandShown;

pub const LABEL: &str = "island";

/// The window, in DIP (src/island/shape.ts keeps the same numbers): room
/// for the full panel (400 wide, up to about 390 tall with everything
/// live) and the glass shadow under it (0 12 32). The page draws the
/// surface at its top centre.
const WIDTH: f64 = 480.0;
const HEIGHT: f64 = 440.0;
/// The pill's top: 16 below the work area's top edge (Figma's boards), or
/// 12 below a dock on the top edge ("The Island sits under the dock, 12
/// below it").
const TOP: f64 = 16.0;
const BELOW_DOCK: f64 = 12.0;

#[derive(Default)]
struct State {
    app: Option<AppHandle>,
    hwnd: Option<HWND>,
    /// The work area, the dock's glass (physical pixels) and the scale.
    area: Option<(Rect, Rect, f64)>,
    live: bool,
    fullscreen: bool,
    shown: bool,
    /// The window on screen, in physical pixels: left, top, width, height.
    frame: Option<(i32, i32, i32, i32)>,
    /// The surface's parts as the page last gave them (physical pixels
    /// from the window's top left).
    parts: Vec<Part>,
    pointer: Pointer,
    /// Watches the surface while the window lets the pointer through.
    sensor: Option<Box<dyn Sensor>>,
    /// Tells the page the pointer came onto the surface.
    #[allow(
        dead_code,
        reason = "read by pointer_entered, which the lead's sensor calls (docs/island-hover.md)"
    )]
    came: Option<fn(&AppHandle, bool)>,
    /// Tells the page a finger tapped the surface, and where (physical
    /// pixels from the window's top left).
    #[allow(
        dead_code,
        reason = "read by pointer_tapped, which the lead's sensor calls (docs/island-hover.md)"
    )]
    tapped: Option<fn(&AppHandle, i32, i32)>,
    /// Whether the window takes the pointer now.
    reach: Reach,
    /// The panel is open and Windows gave the Island the keyboard for it.
    keys: Keys,
    /// Tells the page the Island lost the keyboard while its panel was
    /// open: a click elsewhere.
    #[allow(
        dead_code,
        reason = "read by on_deactivate once the lead gives the page a way to open the panel (docs/island-panel.md)"
    )]
    closed: Option<fn(&AppHandle)>,
    /// The surface across and down the screen, as last logged.
    spans: Vec<(i32, i32)>,
    rows: (i32, i32),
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

/// What the window does with the pointer.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// It lets the pointer through to what is under it.
    #[default]
    Through,
    /// It takes the pointer: the page sees it.
    Taking,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| cell.try_borrow_mut().ok().map(|mut state| work(&mut state)))
}

/// Keeps the app's handle; the window comes once the dock is placed.
pub fn start(app: &AppHandle) {
    with(|state| state.app = Some(app.clone()));
}

/// The dock was placed on `monitor_rect`, its glass at `glass`: the
/// Island goes to the top centre of the work area (primary screen only,
/// v1), made the first time.
pub fn area_changed(monitor_rect: Rect, glass: Rect, scale: f64) {
    let area = monitor::work_area(monitor_rect).unwrap_or(monitor_rect);
    let Some((app, made)) = with(|state| {
        state.area = Some((area, glass, scale));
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

/// The pill's top edge: below the work area's top, or below the dock
/// when the dock lies across the top of it.
fn top(area: Rect, glass: Rect, scale: f64) -> i32 {
    let top = area.top + px(TOP, scale);
    let across_top = glass.width() > glass.height() && glass.top < area.top + area.height() / 2;
    if across_top {
        top.max(glass.bottom + px(BELOW_DOCK, scale))
    } else {
        top
    }
}

fn place(app: &AppHandle) {
    let Some(Some((area, glass, scale))) = with(|state| state.area) else {
        return;
    };
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let width = px(WIDTH, scale);
    let height = px(HEIGHT, scale);
    let x = area.left + (area.width() - width) / 2;
    let size = PhysicalSize::new(
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    );
    if let Err(err) = window.set_size(size) {
        warn!(%err, "island: not sized");
    }
    let y = top(area, glass, scale);
    if let Err(err) = window.set_position(PhysicalPosition::new(x, y)) {
        warn!(%err, "island: not placed");
    }
    // The surface's parts moved with the window; the pointer did not.
    let at = popup::pointer();
    let hold = with(|state| {
        state.frame = Some((x, y, width, height));
        let parts = on_screen(&state.parts, x, y, width, height);
        let frame = Rect {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        state.pointer.placed(frame, parts, at)
    });
    if let Some(hold) = hold {
        apply(app, &hold);
    }
}

/// The app's sensor for the Island's pointer, and how the page is told
/// the pointer came (`came`) or a finger tapped the surface (`tapped`).
/// Called once at start-up, before the window is made.
#[allow(
    dead_code,
    reason = "called by the island_hit command and the app's start-up, which the lead adds (docs/island-hover.md)"
)]
pub fn watch_pointer(
    sensor: Box<dyn Sensor>,
    came: fn(&AppHandle, bool),
    tapped: fn(&AppHandle, i32, i32),
) {
    with(|state| {
        state.sensor = Some(sensor);
        state.came = Some(came);
        state.tapped = Some(tapped);
    });
}

/// A finger tapped the surface at `at` (screen pixels). The window does
/// not take the pointer for a finger: the page is told where, and does
/// what was tapped. So a tap beside the Island is never the Island's.
#[allow(
    dead_code,
    reason = "called by the app's start-up, which the lead adds (docs/island-hover.md)"
)]
pub fn pointer_tapped(at: (i32, i32)) {
    let Some((app, tapped, x, y)) = with(|state| {
        let app = state.app.clone()?;
        let (left, top, _, _) = state.frame?;
        Some((app, state.tapped?, at.0 - left, at.1 - top))
    })
    .flatten() else {
        return;
    };
    tapped(&app, x, y);
}

/// The app's UI thread did not answer for a while (the hang detector says
/// so once it does again). Windows may have taken the sensor's mouse hook
/// out meanwhile, without a word: the sensor sets up again, and the
/// pointer is checked where it is now, so a window that takes the pointer
/// with the pointer elsewhere lets go at once. Any thread.
#[allow(
    dead_code,
    reason = "called by the hang detector, which the lead wires (docs/island-hover.md)"
)]
pub fn ui_stalled(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        let taking = with(|state| {
            if state.reach != Reach::Taking {
                return false;
            }
            if let Some(sensor) = state.sensor.as_mut() {
                sensor.restore();
            }
            true
        });
        if taking == Some(true) {
            pointer_sensed(popup::pointer(), false);
        }
    });
}

/// The page's word: the surface covers `parts` (physical pixels from the
/// window's top left; none while nothing shows) and the pointer is on it
/// (`inside`) or not. The window takes the pointer only if the pointer
/// really is on those parts now.
#[allow(
    dead_code,
    reason = "called by the island_hit command and the app's start-up, which the lead adds (docs/island-hover.md)"
)]
pub fn hit(parts: Vec<Part>, inside: bool) {
    let at = popup::pointer();
    let Some((app, hold)) = with(|state| {
        let app = state.app.clone()?;
        let (left, top, width, height) = state.frame?;
        let on = on_screen(&parts, left, top, width, height);
        state.parts = parts;
        // Where the surface is on screen, said when it changes (a new
        // state or level, a split, a merge): rare, and what CI aims by.
        let across = spans(&on);
        let rows = (
            on.iter().map(|part| part.top).min().unwrap_or(0),
            on.iter().map(|part| part.bottom).max().unwrap_or(0),
        );
        if (across.as_slice(), rows) != (state.spans.as_slice(), state.rows) {
            info!(spans = ?across, top = rows.0, bottom = rows.1, "island: surface");
            state.spans = across;
            state.rows = rows;
        }
        Some((app, state.pointer.hit(on, inside, at)))
    })
    .flatten() else {
        return;
    };
    apply(&app, &hold);
}

/// The sensor says the pointer is at `at` (`pressed`: it came onto the
/// surface with a tap or a left click). Watching the surface, the window
/// takes the pointer and the page is told, so it can open for a tap it did
/// not see. While the window takes the pointer, `at` is off the surface,
/// and the sensor says so before Windows has given that move or press to a
/// window: the window lets the pointer through at once, whatever the page
/// is doing, and the event goes to the window that is really under it.
#[allow(
    dead_code,
    reason = "called by the island_hit command and the app's start-up, which the lead adds (docs/island-hover.md)"
)]
pub fn pointer_sensed(at: (i32, i32), pressed: bool) {
    let Some((app, hold, sensed, came)) = with(|state| {
        let app = state.app.clone()?;
        let (hold, sensed) = state.pointer.sensed(at);
        Some((app, hold, sensed, state.came))
    })
    .flatten() else {
        return;
    };
    apply(&app, &hold);
    if sensed == Sensed::Came
        && let Some(came) = came
    {
        came(&app, pressed);
    }
}

/// The measurement build makes the Island's page hang: its script runs a
/// loop for `BENCH_HANG_MS`, so it draws nothing, hears nothing and says
/// nothing meanwhile. CI then checks that a press beside the Island still
/// reaches the window behind (scripts/ci/island-pointer.ps1): the core
/// lets the pointer through on its own.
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

/// The page began to load: at start, or again after a recycle sent it
/// away. What it drew is gone, so the window has no surface, takes no
/// pointer and is not live until the new page says so.
fn page_left() {
    let Some(Some((app, hold))) = with(|state| {
        let app = state.app.clone()?;
        state.parts.clear();
        // The new page's surface is said again, even if it is the same.
        state.spans.clear();
        state.rows = (0, 0);
        Some((app, state.pointer.reset()))
    }) else {
        return;
    };
    apply(&app, &hold);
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

/// Makes the window and the sensor do what `hold` says. In an order that
/// never leaves the window taking the pointer unwatched: to take it, the
/// sensor guards first; to let it through, the window lets go first.
fn apply(app: &AppHandle, hold: &Hold) {
    // The sensor is taken out while it is called: arming it moves a
    // window, and nothing it sends back may find this state borrowed.
    let Some((sensor, was)) = with(|state| (state.sensor.take(), state.reach)) else {
        return;
    };
    let Some(mut sensor) = sensor else {
        // No sensor: the window lets the pointer through, as it always
        // has. Or this is a call from inside the one below (the mouse hook
        // can call back while the sensor's window is being moved): that
        // one does what holds once it is done.
        return;
    };
    let reach = if matches!(hold, Hold::Taking { .. }) {
        Reach::Taking
    } else {
        Reach::Through
    };
    let hand_over = |reach: Reach| {
        if reach == was {
            return;
        }
        // Rare (once as the pointer comes, once as it goes), and what CI
        // reads to know the hand-over happened.
        match reach {
            Reach::Taking => info!("island: takes the pointer"),
            Reach::Through => info!("island: lets the pointer through"),
        }
        if let Some(window) = app.get_webview_window(LABEL)
            && let Err(err) = window.set_ignore_cursor_events(reach == Reach::Through)
        {
            warn!(%err, ?reach, "island: the pointer was not handed over");
        }
    };
    match hold {
        // The window lets go, then the surface is watched for the pointer
        // coming.
        Hold::Watching(parts) => {
            hand_over(reach);
            sensor.arm(parts);
        }
        // The sensor says the moment the pointer is off the surface,
        // before Windows gives that event to a window; then the window
        // takes the pointer.
        Hold::Taking { surface, around } => {
            sensor.guard(surface, around);
            hand_over(reach);
        }
        Hold::Through => {
            hand_over(reach);
            sensor.disarm();
        }
    }
    let now = with(|state| {
        state.sensor = Some(sensor);
        state.reach = reach;
        state.pointer.hold()
    });
    // Something was said meanwhile: do what holds now.
    if let Some(now) = now
        && now != *hold
    {
        apply(app, &now);
    }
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
        let Some(Some(hwnd)) = with(|state| state.hwnd) else {
            return false;
        };
        let took = popup::take_foreground(hwnd);
        with(|state| {
            state.keys = if took { Keys::Panel } else { Keys::Elsewhere };
        });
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

/// The Island's window stopped being the active one. With the panel open
/// that is a click elsewhere: the page closes it.
fn on_deactivate(_hwnd: HWND) {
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

/// Shows the window while something is live and no full-screen app is in
/// front; hides it otherwise.
fn refresh() {
    let Some(Some((hwnd, show, changed))) = with(|state| {
        let hwnd = state.hwnd?;
        let show = state.live && !state.fullscreen;
        let changed = show != state.shown;
        state.shown = show;
        Some((hwnd, show, changed))
    }) else {
        return;
    };
    if !changed {
        return;
    }
    if show {
        popup::show(hwnd);
        info!("island: shown");
    } else {
        popup::hide(hwnd);
        info!("island: hidden");
    }
    let Some(Some(app)) = with(|state| state.app.clone()) else {
        return;
    };
    // Hidden, nothing takes or watches the pointer, and the keyboard goes
    // back if the panel had it.
    if !show && with(|state| std::mem::take(&mut state.keys)) == Some(Keys::Panel) {
        crate::apps::return_keyboard();
    }
    if let Some(hold) = with(|state| state.pointer.shown(show)) {
        apply(&app, &hold);
    }
    if let Err(err) = IslandShown(show).emit_to(&app, LABEL) {
        warn!(%err, "island: the page was not told it shows");
    }
}
