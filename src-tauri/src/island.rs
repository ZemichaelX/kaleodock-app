//! The Island (docs: the spec-island-2 branch's docs/island-2.md, Figma
//! "Island 2.0" 729:74138): one glass surface at the top centre of the
//! work area that shows what is live. Part 1 brings the window and the
//! compact level of Music and Timer.
//!
//! The window is made once the dock is placed and stays warm, hidden, so
//! a live state never waits for a web view. The page says when something
//! is live (`live`); the window shows without taking activation, and
//! hides again once nothing is, or while a full-screen app is in front.
//! It is click-through for now: the compact level has nothing to press,
//! and a click on the Island must never land on nothing. The hover and
//! panel levels bring a hit shape of their own.

use std::cell::RefCell;

use kaleo_core::appbar::Rect;
use kaleo_core::win::{monitor, popup};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};
use tauri_specta::Event;
use tracing::{info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::IslandShown;

pub const LABEL: &str = "island";

/// The window, in DIP: room for the widest compact state and its shadow
/// (0 12 32 under a 44 px pill). The page draws the pill at its top.
const WIDTH: f64 = 480.0;
const HEIGHT: f64 = 104.0;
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
}

fn create(app: &AppHandle) {
    let built = crate::surfaces::build(crate::surfaces::builder(
        app,
        LABEL,
        "index.html?view=island",
        "Kaleo Dock Island",
    ));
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
    with(|state| state.hwnd = Some(hwnd));
    place(app);
    info!("island: window made, warm and hidden");
    refresh();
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
    if let Some(Some(app)) = with(|state| state.app.clone())
        && let Err(err) = IslandShown(show).emit_to(&app, LABEL)
    {
        warn!(%err, "island: the page was not told it shows");
    }
}
