//! Desktop widgets (step 7): one window over the primary screen's work area,
//! kept at the bottom of the window order, so widgets sit on the desktop
//! under every app. It exists only while a widget is out: with none, there
//! is no window and nothing to pay for.
//!
//! The window is clipped to the widgets (and the room for their shadows),
//! so a click anywhere else reaches the desktop. While a widget is dragged
//! the clip comes off, so it can be drawn wherever it goes; the drop puts
//! it back around the new place.
//!
//! While nobody can see the widgets (a maximised or full-screen window over
//! all of them, a locked session, the screen off) the page is told it is
//! hidden: its clocks and readings stop, nothing is painted, and all of it
//! catches up the moment they can be seen again. Alarms, reminders and
//! Keep awake are the core's and go on.
//!
//! Everything here runs on the main thread (setup, the dock's placement,
//! IPC commands and menu choices), so the state is thread-local.

use std::cell::RefCell;

use kaleo_core::appbar::Rect;
use kaleo_core::cover::Rest;
use kaleo_core::glass::{Shows, Surface, TextLook};
use kaleo_core::recycle::Change;
use kaleo_core::widgets::{Added, PlacedWidget, Placing, WidgetKind, WidgetLayout, WidgetSize};
use kaleo_core::win::cover::CoverWatch;
use kaleo_core::win::{clock, desktop_layer, popup};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{
    CalendarView, WaitingWidget, WidgetLook, WidgetView, WidgetsChanged, WidgetsView,
};

pub const LABEL: &str = "widgets";

/// Room kept clickable around a widget for its shadow (0 12 32: 32 of
/// blur, 12 down), DIP.
const SHADOW_SIDE: i32 = 32;
const SHADOW_TOP: i32 = 20;
const SHADOW_BOTTOM: i32 = 44;

#[derive(Default)]
struct State {
    app: Option<AppHandle>,
    /// As it is saved, with what this build holds back and what waits for
    /// room: changes and saves go by it, drawing by `layout.shown()`.
    layout: WidgetLayout,
    /// The work area in physical pixels, and its scale.
    area: Option<(Rect, f64)>,
    hwnd: Option<HWND>,
    /// Whether anyone can see the widgets. `shown` once the page has drawn
    /// and the window is on screen.
    rest: Rest,
    /// The page was told it is hidden.
    resting: bool,
    /// Looks out for a window over the widgets while they are on screen,
    /// and which watch that is: news of an earlier one is old.
    cover: Option<CoverWatch>,
    watch: u32,
    dragging: bool,
    calendar: Option<CalendarView>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| cell.try_borrow_mut().ok().map(|mut state| work(&mut state)))
}

/// Takes the saved widgets. The window comes once the dock is placed.
pub fn start(app: &AppHandle, layout: WidgetLayout) {
    let held = layout.held().len();
    info!(widgets = layout.items.len() - held, held, "widgets: loaded");
    let alarms = layout
        .items
        .iter()
        .filter(|item| item.kind == WidgetKind::Alarm);
    crate::local::ring::start(app, alarms.map(|item| item.id).collect());
    with(|state| {
        state.app = Some(app.clone());
        state.layout = layout;
        if state.layout.tidy() {
            save(&state.layout);
        }
        state.calendar = Some(read_calendar());
    });
}

/// The work area, where the widgets go, may have changed (the dock's band,
/// a new resolution or scale).
pub fn area_changed(area: Rect, scale: f64) {
    let changed = with(|state| {
        if state.area == Some((area, scale)) {
            return false;
        }
        state.area = Some((area, scale));
        if let Some(cover) = &state.cover {
            cover.set_area(area);
        }
        let waited = state.layout.waiting.len();
        if state.layout.arrange(dip_size(area, scale)) {
            save(&state.layout);
        }
        if state.layout.waiting.len() > waited {
            log_waiting();
        }
        true
    })
    .unwrap_or(false);
    if changed {
        debug!(?area, scale, "widgets: work area");
        refresh();
    }
}

/// Windows' settings changed: the regional format may count weeks another
/// way now.
pub fn settings_changed() {
    let calendar = read_calendar();
    let changed = with(|state| {
        let changed = state.calendar.as_ref() != Some(&calendar);
        state.calendar = Some(calendar);
        changed
    })
    .unwrap_or(false);
    if changed {
        info!("widgets: the regional format changed");
        publish();
    }
}

fn read_calendar() -> CalendarView {
    let calendar = desktop_layer::calendar();
    let format = clock::format();
    CalendarView {
        locale: format.locale,
        first_day: calendar.first_day,
        first_week: calendar.first_week,
        hour12: format.hour12,
    }
}

/// What the page draws.
pub fn view() -> Option<WidgetsView> {
    with(|state| {
        let shown = state.layout.shown();
        let mut looks = looks(&shown.items, state.area).into_iter();
        WidgetsView {
            items: shown
                .items
                .iter()
                .map(|item| WidgetView {
                    id: item.id,
                    kind: item.kind.into(),
                    size: item.size.into(),
                    x: item.x,
                    y: item.y,
                    look: looks.next().flatten(),
                })
                .collect(),
            calendar: state.calendar.clone().unwrap_or_else(read_calendar),
            dock: shown.dock,
            held: state.layout.held(),
            waiting: state
                .layout
                .waiting_items()
                .iter()
                .map(|item| WaitingWidget {
                    id: item.id,
                    kind: item.kind.into(),
                    size: item.size.into(),
                })
                .collect(),
        }
    })
}

/// Whether each of `items` can be read over the wallpaper where it is.
fn looks(items: &[PlacedWidget], area: Option<(Rect, f64)>) -> Vec<Option<WidgetLook>> {
    let Some((area, scale)) = area else {
        return Vec::new();
    };
    let surfaces = items.iter().map(|item| {
        let (left, top) = (
            area.left + to_px(item.x, scale),
            area.top + to_px(item.y, scale),
        );
        let (width, height) = item.size.dip();
        Surface {
            shows: Shows::Widget(item.kind, item.size),
            area: Rect {
                left,
                top,
                right: left + to_px(width, scale),
                bottom: top + to_px(height, scale),
            },
        }
    });
    let looks = crate::glass::widget_looks(surfaces.collect());
    let drawn = |look: TextLook| WidgetLook {
        dark: look.tone.is_dark(),
        guard: look.guard.unwrap_or(0),
    };
    looks.into_iter().map(|look| look.map(drawn)).collect()
}

/// The widgets whose tiles the dock shows.
fn docked() -> Vec<WidgetKind> {
    with(|state| {
        let shown = state.layout.shown();
        let docked = shown.items.iter().filter(|item| shown.docked(item.id));
        docked.map(|item| item.kind).collect()
    })
    .unwrap_or_default()
}

/// The wallpaper, the glass or the tone changed: each widget looks again
/// whether it can be read.
pub fn desk_changed() {
    publish();
}

/// Whether a widget of `kind` can be seen, on the desktop or in the dock.
pub fn has(kind: WidgetKind) -> bool {
    with(|state| state.layout.has(kind)).unwrap_or(false)
}

/// Whether a widget of `kind` waits for room on the desktop.
pub fn waits(kind: WidgetKind) -> bool {
    with(|state| state.layout.waits(kind)).unwrap_or(false)
}

/// Whether a widget of `kind` was added and not removed since. One that waits
/// for room counts too: what it does goes on, and what it kept stays.
fn out(kind: WidgetKind) -> bool {
    with(|state| state.layout.items.iter().any(|item| item.kind == kind)).unwrap_or(false)
}

/// Puts a new widget of `kind` on the desktop, at M.
pub fn add(kind: WidgetKind) -> Option<Added> {
    add_sized(kind, WidgetSize::M)
}

/// Puts a new widget of `kind` in the dock, for the library: the one that
/// is out already, or a new one at M. In the dock already, nothing changes.
/// The dock has room of its own, so one that waits for room on the desktop
/// has its tile too. Returns whether it is there.
pub fn add_to_dock(kind: WidgetKind) -> bool {
    if !kind.docks() {
        warn!(kind = kind.name(), "widgets: this one has no dock tile");
        return false;
    }
    if !has(kind) && !waits(kind) {
        add(kind);
    }
    let found = with(|state| {
        let layout = &state.layout;
        let of_kind = || layout.items.iter().filter(|item| item.kind == kind);
        of_kind()
            .rfind(|item| layout.docked(item.id))
            .or_else(|| of_kind().rfind(|item| !layout.waiting.contains(&item.id)))
            .or_else(|| of_kind().next_back())
            .map(|item| item.id)
    })
    .flatten();
    // Pinned already, nothing changes.
    if let Some(id) = found {
        set_docked(id, true);
    }
    found.is_some()
}

/// Puts a new widget of `kind` on the desktop at `size`, or has it wait
/// for room. `None` when it wasn't added.
pub fn add_sized(kind: WidgetKind, size: WidgetSize) -> Option<Added> {
    let added = with(|state| {
        let (area, scale) = state.area?;
        let added = state.layout.add(kind, size, dip_size(area, scale));
        save(&state.layout);
        Some(added)
    })
    .flatten();
    match added {
        Some(Added::Placed(id)) => info!(id, kind = kind.name(), "widgets: added"),
        Some(Added::Waiting(_)) => log_waiting(),
        None => warn!("widgets: not added, the dock isn't placed yet"),
    }
    if added.is_some() {
        refresh();
    }
    added
}

/// Places a widget that waits for room, at its own size or at a smaller
/// one the user chose.
pub fn place_waiting(id: u32, size: WidgetSize) -> Placing {
    let answer = with(|state| {
        let (area, scale) = state.area?;
        let answer = state.layout.place_waiting(id, size, dip_size(area, scale));
        if answer == Placing::Placed {
            save(&state.layout);
        }
        Some(answer)
    })
    .flatten()
    .unwrap_or(Placing::Refused);
    if answer == Placing::Placed {
        info!("widgets: one waiting was placed");
        refresh();
    }
    answer
}

/// Which one it is stays out of the log.
fn log_waiting() {
    info!("widgets: one waiting for space");
}

/// Something may have made room: the widgets waiting for it take it, and
/// the layout is saved.
fn settle_and_save(state: &mut State) {
    if let Some((area, scale)) = state.area
        && state.layout.settle(dip_size(area, scale))
    {
        info!("widgets: one waiting found room");
    }
    save(&state.layout);
}

pub fn move_widget(id: u32, x: i32, y: i32) {
    let moved = with(|state| {
        let (area, scale) = state.area?;
        let moved = state.layout.move_to(id, x, y, dip_size(area, scale));
        state.dragging = false;
        if moved {
            settle_and_save(state);
        }
        Some(moved)
    })
    .flatten()
    .unwrap_or(false);
    debug!(id, x, y, moved, "widgets: moved");
    // The clip goes back round the widgets whether or not it moved, and the
    // page always hears back: it draws the dropped widget where it let go
    // until a new layout arrives.
    clip();
    publish();
}

pub fn set_dragging(dragging: bool) {
    with(|state| state.dragging = dragging);
    clip();
}

fn resize(id: u32, size: WidgetSize) {
    let resized = with(|state| {
        let (area, scale) = state.area?;
        let resized = state.layout.resize(id, size, dip_size(area, scale));
        if resized {
            settle_and_save(state);
        }
        Some(resized)
    })
    .flatten()
    .unwrap_or(false);
    if resized {
        info!(id, ?size, "widgets: resized");
        refresh();
    }
}

/// Takes a widget away for good, out or waiting for room, and stops what it
/// does.
pub fn remove(id: u32) {
    let removed = with(|state| {
        let removed = state.layout.remove(id);
        if removed {
            settle_and_save(state);
        }
        removed
    })
    .unwrap_or(false);
    if removed {
        info!(id, "widgets: removed");
        crate::local::forget(id);
        // Only removing the last one stops it: one that waits for room
        // goes on.
        if !with(|state| state.layout.works(WidgetKind::KeepAwake)).unwrap_or(false) {
            crate::keep_awake::stop("its widget was removed");
        }
        refresh();
    }
}

/// Gives the widgets window the keyboard, for a widget's text field (the
/// Weather widget's city search). A click never activates it, so typing
/// would otherwise go to the app in front. It gives the keyboard back as
/// soon as the user clicks anywhere else, like any window.
pub fn take_keyboard() {
    let Some(hwnd) = with(|state| state.hwnd).flatten() else {
        return;
    };
    if !popup::take_foreground(hwnd) {
        warn!("widgets: Windows kept the keyboard with the app in front");
    }
}

/// A widget's menu: the other two sizes, then "Remove widget".
pub fn open_menu(id: u32, keyboard: bool) {
    let Some((size, dock)) = with(|state| {
        let item = state.layout.items.iter().find(|item| item.id == id)?;
        let dock = if state.layout.docked(id) {
            crate::menu::DockRow::Unpin
        } else if item.kind.docks() {
            crate::menu::DockRow::Pin
        } else {
            crate::menu::DockRow::None
        };
        Some((item.size, dock))
    })
    .flatten() else {
        return;
    };
    crate::menu::open_widget_menu(id, size, dock, keyboard, move |choice| match choice {
        crate::menu::WidgetChoice::Size(size) => resize(id, size),
        crate::menu::WidgetChoice::Pin => set_docked(id, true),
        crate::menu::WidgetChoice::Unpin => set_docked(id, false),
        crate::menu::WidgetChoice::Remove => remove(id),
    });
}

/// A widget's tile in the dock: its menu beside the tile, "Unpin from
/// dock".
pub fn open_dock_menu(id: u32, anchor: crate::ipc::PxRect, keyboard: bool) {
    if !with(|state| state.layout.docked(id)).unwrap_or(false) {
        return;
    }
    crate::menu::open_dock_widget_menu(id, anchor, keyboard, move || set_docked(id, false));
}

/// Pins widget `id` to the dock or takes it out; the desktop widget stays.
fn set_docked(id: u32, docked: bool) {
    let changed = with(|state| {
        let changed = if docked {
            state.layout.pin(id)
        } else {
            state.layout.unpin(id)
        };
        if changed {
            save(&state.layout);
        }
        changed
    })
    .unwrap_or(false);
    if changed {
        info!(id, docked, "widgets: dock pins changed");
        publish();
    }
}

fn save(layout: &WidgetLayout) {
    let layout = layout.clone();
    crate::settings_write::change("widgets", move |settings| settings.widgets = layout);
}

/// The work area's size in DIP.
fn dip_size(area: Rect, scale: f64) -> (i32, i32) {
    (to_dip(area.width(), scale), to_dip(area.height(), scale))
}

#[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn to_dip(px: i32, scale: f64) -> i32 {
    (f64::from(px) / scale).round() as i32
}

#[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn to_px(dip: i32, scale: f64) -> i32 {
    (f64::from(dip) * scale).round() as i32
}

/// Brings the window in line with the layout: made when the first widget
/// comes out, gone with the last, placed over the work area and clipped.
fn refresh() {
    let Some((Some(app), empty, hwnd, area)) = with(|state| {
        (
            state.app.clone(),
            // The page of one that waits still does its work (Desktop.tsx).
            state.layout.shown().items.is_empty() && state.layout.waiting_items().is_empty(),
            state.hwnd,
            state.area,
        )
    }) else {
        return;
    };
    match (hwnd, area) {
        (Some(_), _) if empty => close(&app),
        (Some(hwnd), Some((area, _))) => {
            if let Err(err) = desktop_layer::place(hwnd, area) {
                warn!(%err, "widgets: the window did not move");
            }
            clip();
        }
        (None, Some(_)) if !empty => create_later(&app),
        _ => {}
    }
    // Without a window too: the dock draws the pinned ones' tiles.
    publish();
}

/// Makes the window from a main-thread task of its own: a web view made
/// inside another's creation (the dock's placement can run in one) hangs.
fn create_later(app: &AppHandle) {
    let handle = app.clone();
    crate::surfaces::on_main_when_free(app, move || {
        let made = with(|state| state.hwnd.is_some()).unwrap_or(true);
        if !made {
            create(&handle);
        }
    });
}

fn create(app: &AppHandle) {
    let Some((area, _)) = with(|state| state.area).flatten() else {
        return;
    };
    let built = crate::surfaces::build(
        crate::surfaces::builder(app, LABEL, "index.html?view=widgets", "Kaleo Dock widgets")
            .always_on_top(false),
    );
    let (window, hwnd) = match built {
        Ok(built) => built,
        Err(err) => {
            warn!(%err, "widgets: no window, so no widgets on the desktop");
            return;
        }
    };
    if let Err(err) = desktop_layer::keep_at_bottom(hwnd) {
        warn!(%err, "widgets: the window may rise over apps");
    }
    if let Err(err) = desktop_layer::place(hwnd, area) {
        warn!(%err, "widgets: the window was not placed");
    }
    crate::memory::match_level(app, &window);
    with(|state| {
        state.hwnd = Some(hwnd);
        unwatch(state);
    });
    clip();
    info!("widgets: window made");
}

fn close(app: &AppHandle) {
    with(|state| {
        state.hwnd = None;
        unwatch(state);
        state.dragging = false;
    });
    if let Some(window) = app.get_webview_window(LABEL)
        && let Err(err) = window.destroy()
    {
        warn!(%err, "widgets: the window was not closed");
    }
    info!("widgets: window closed, none out");
}

/// The page drew the widgets: the window shows, still at the bottom.
pub fn drawn() {
    let first = with(|state| {
        let first = !state.rest.shown;
        state.rest.shown = true;
        state.hwnd.filter(|_| first)
    })
    .flatten();
    if let Some(hwnd) = first {
        popup::show(hwnd);
        if let Some(area) = with(|state| state.area.map(|(area, _)| area)).flatten()
            && let Err(err) = desktop_layer::place(hwnd, area)
        {
            warn!(%err, "widgets: the window did not settle at the bottom");
        }
        info!("widgets: shown");
        watch_cover();
    }
}

/// Starts looking out for a window over the widgets, now that they show.
fn watch_cover() {
    let Some((app, area, watch)) = with(|state| {
        state.watch = state.watch.wrapping_add(1);
        Some((state.app.clone()?, state.area?.0, state.watch))
    })
    .flatten() else {
        return;
    };
    let cover = CoverWatch::start(
        area,
        Box::new(move |covered| {
            let _ = app.run_on_main_thread(move || {
                with(|state| {
                    if state.watch == watch {
                        state.rest.covered = covered;
                    }
                });
                rest();
            });
        }),
    );
    with(|state| state.cover = cover);
    // The screen may be dark already.
    rest();
}

/// The window is new or gone: nothing is known of what covers it.
fn unwatch(state: &mut State) {
    state.cover = None;
    state.watch = state.watch.wrapping_add(1);
    state.rest.shown = false;
    state.rest.covered = false;
    state.resting = false;
}

/// The session was locked or unlocked, the screen went off or on, or a
/// full-screen app came or went.
pub fn sight_changed(change: Change) {
    with(|state| {
        state.rest.sight = state.rest.sight.with(change);
        if let Some(cover) = &state.cover {
            cover.look();
        }
    });
    rest();
}

/// Tells the page whether it can be seen, if that changed. Only the host
/// can: `WebView2` doesn't notice a window over its own.
fn rest() {
    let Some((app, resting, why)) = with(|state| {
        let resting = state.rest.resting();
        if state.resting == resting || state.hwnd.is_none() {
            return None;
        }
        state.resting = resting;
        Some((state.app.clone()?, resting, state.rest.why()))
    })
    .flatten() else {
        return;
    };
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let told = window.with_webview(move |webview| {
        // SAFETY: a COM call on the live controller, on the UI thread where
        // `with_webview` runs this closure.
        match unsafe { webview.controller().SetIsVisible(!resting) } {
            Ok(()) => info!(why, resting, "widgets: page"),
            Err(err) => warn!(%err, resting, "widgets: the page was not told"),
        }
    });
    if let Err(err) = told {
        warn!(%err, "widgets: no page to tell");
    }
}

/// Clips the window to the widgets and their shadows, or takes the clip
/// off while one is dragged.
fn clip() {
    let Some((hwnd, parts)) = with(|state| {
        let hwnd = state.hwnd?;
        if state.dragging {
            return Some((hwnd, None));
        }
        let (_, scale) = state.area?;
        let mut parts = state
            .layout
            .shown()
            .items
            .iter()
            .map(|item| {
                let (width, height) = item.size.dip();
                Rect {
                    left: to_px(item.x - SHADOW_SIDE, scale),
                    top: to_px(item.y - SHADOW_TOP, scale),
                    right: to_px(item.x + width + SHADOW_SIDE, scale),
                    bottom: to_px(item.y + height + SHADOW_BOTTOM, scale),
                }
            })
            .collect::<Vec<_>>();
        if parts.is_empty() {
            // Only waiting ones: nothing of the window may take a click.
            parts.push(Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            });
        }
        Some((hwnd, Some(parts)))
    })
    .flatten() else {
        return;
    };
    match parts {
        Some(parts) => popup::clip_parts(hwnd, &parts),
        None => popup::clip(hwnd, None),
    }
}

fn publish() {
    let Some(app) = with(|state| state.app.clone()).flatten() else {
        return;
    };
    let Some(view) = view() else {
        return;
    };
    // Its streams count also while nobody sees it.
    let timer = has(WidgetKind::LiveTimer) || waits(WidgetKind::LiveTimer);
    crate::online::obs::follow(&app, timer);
    // A timer no widget shows any more ends with the last one.
    if !out(WidgetKind::SleepTimer) {
        crate::local::sleep::stop();
    }
    if !out(WidgetKind::DoNotDisturb)
        && !out(WidgetKind::Commands)
        && crate::local::quiet_until::read().is_some()
    {
        crate::tray::set_quiet(false);
    }
    crate::local::played::wanted(out(WidgetKind::RecentlyPlayed));
    crate::local::games::wanted(out(WidgetKind::GameLibrary) || out(WidgetKind::SessionTimer));
    crate::local::usage::wanted(out(WidgetKind::ScreenTime) || out(WidgetKind::QuickLauncher));
    crate::local::claude::wanted(out(WidgetKind::ClaudeCode));
    crate::local::git::wanted(out(WidgetKind::GitBranch));
    crate::local::clips::wanted(&app, out(WidgetKind::ClipboardHistory));
    crate::local::exports::wanted(&app, out(WidgetKind::ExportProgress));
    crate::local::ruler::wanted(out(WidgetKind::Ruler));
    crate::local::reference::wanted(&app, out(WidgetKind::ReferenceImage));
    // The dock draws the pinned widgets' tiles, and has to be read with them.
    crate::tone::settle_dock(&app, Some(docked()));
    if let Err(err) = WidgetsChanged(view.clone()).emit_to(&app, crate::dock::LABEL) {
        warn!(%err, "widgets: the dock was not told");
    }
    if app.get_webview_window(LABEL).is_none() {
        return;
    }
    if let Err(err) = WidgetsChanged(view).emit_to(&app, LABEL) {
        warn!(%err, "widgets: the page was not told");
    }
}
