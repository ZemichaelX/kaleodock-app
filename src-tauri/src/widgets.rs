//! Desktop widgets (step 7): one window over the primary screen's work area,
//! kept right on the desktop and under every app, also when Win+D lifts the
//! desktop over the apps. It exists only while a widget is out: with none, there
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
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use kaleo_core::appbar::Rect;
use kaleo_core::cover::Rest;
use kaleo_core::edit::WidgetsChange;
use kaleo_core::glass::{Named, Shows, Surface};
use kaleo_core::keys_route;
use kaleo_core::recycle::Change;
use kaleo_core::scenes::{Changes, SceneId};
use kaleo_core::settings::Settings;
use kaleo_core::widgets::{
    Added, PlacedWidget, Placing, TakenOut, WidgetKind, WidgetLayout, WidgetSize, again,
    note_taken_out, wanted,
};
use kaleo_core::win::cover::{CoverWatch, solid_frames};
use kaleo_core::win::{clock, desktop_layer, popup};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::glass::WidgetOn;
use crate::ipc::{CalendarView, IconBehind, KeysToWidget, WidgetLook, WidgetsChanged, WidgetsView};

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
    /// The Scene `layout` is of; `None` for the Desktop.
    scene: Option<SceneId>,
    /// The widgets put away with the Desktop and the other Scenes
    /// (`crate::scenes`): not removed, so what they keep stays and those
    /// that ring or remind still do.
    away: Vec<PlacedWidget>,
    /// Those that were only in the dock and were taken out of it: what they
    /// keep stays, and does nothing.
    taken_out: Vec<TakenOut>,
    /// What was changed here and isn't in the file yet.
    changes: Changes<WidgetLayout>,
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
    /// The kinds the user removed one of in this run.
    removed: Vec<WidgetKind>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// The number of the last change to the widgets that is in the file.
static SAVED: AtomicU64 = AtomicU64::new(0);

/// The highest number given to a widget, whatever Scene it is in: widgets
/// are added here and, with a Scene's first time, by the settings' writer,
/// each before the other's are saved.
static HIGHEST: AtomicU32 = AtomicU32::new(0);

/// Takes `many` numbers for new widgets, above `known` and every number
/// given so far. Returns the one below them. Any thread.
pub fn take_numbers(known: u32, many: u32) -> u32 {
    let taken = HIGHEST.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |highest| {
        Some(highest.max(known).saturating_add(many))
    });
    taken.unwrap_or_else(|highest| highest).max(known)
}

fn with<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|cell| cell.try_borrow_mut().ok().map(|mut state| work(&mut state)))
}

/// Takes the saved widgets. The window comes once the dock is placed.
pub fn start(app: &AppHandle, layout: WidgetLayout, taken_out: Vec<TakenOut>) {
    let held = layout.held().len();
    info!(widgets = layout.items.len() - held, held, "widgets: loaded");
    let away = crate::scenes::away();
    let alarms = layout
        .items
        .iter()
        .chain(&away)
        .filter(|item| item.kind == WidgetKind::Alarm);
    if crate::settings_write::is_shut() {
        crate::local::ring::leave_kept();
    }
    let known = !crate::settings_write::not_all_known();
    crate::local::ring::start(app, known.then(|| alarms.map(|item| item.id).collect()));
    let out = layout.items.iter().chain(&away).map(|item| item.id);
    let out = out.chain(taken_out.iter().map(|one| one.id));
    take_numbers(out.max().unwrap_or_default().max(layout.above), 0);
    take_numbers(crate::settings_write::unseen(), 0);
    with(|state| {
        state.app = Some(app.clone());
        state.layout = layout;
        state.scene = crate::scenes::on();
        state.away = away;
        state.taken_out = taken_out;
        if state.layout.tidy() {
            save(state);
        }
        state.calendar = Some(read_calendar());
    });
}

/// A Scene's widgets, or the Desktop's, as the settings file has them.
pub struct FromFile {
    pub scene: Option<SceneId>,
    pub layout: WidgetLayout,
    /// What is put away, with what it is of.
    pub away: Vec<(Option<SceneId>, WidgetLayout)>,
    /// The last change made here that is in it.
    pub saved: u64,
}

impl FromFile {
    /// On the settings writer's thread, so [`SAVED`] is what the file has.
    pub fn new(settings: &Settings) -> Self {
        Self {
            scene: settings.scenes.on,
            layout: settings.widgets.clone(),
            away: settings.scenes.put_away_widgets(),
            saved: SAVED.load(Ordering::SeqCst),
        }
    }
}

/// Another Scene is on, or the Desktop is back: its widgets take the place
/// of the ones out. A change made here since the file was written is newer
/// than what it says.
pub fn show_scene(file: FromFile) {
    with(|state| {
        state.scene = file.scene;
        state.layout = state.changes.newest(file.scene, file.saved, file.layout);
        state.away = file
            .away
            .into_iter()
            .flat_map(|(scene, layout)| state.changes.newest(scene, file.saved, layout).items)
            .collect();
        state.dragging = false;
        let tidied = state.layout.tidy();
        // The screen may have changed since they were last out.
        let arranged = state
            .area
            .is_some_and(|(area, scale)| state.layout.arrange(dip_size(area, scale)));
        if tidied || arranged {
            save(state);
        }
    });
    refresh();
}

/// The work area in DIP, once the dock is placed.
pub fn area() -> Option<(i32, i32)> {
    with(|state| state.area.map(|(area, scale)| dip_size(area, scale))).flatten()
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
            save(state);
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
        locale: format.page_locale(),
        first_day: calendar.first_day,
        first_week: calendar.first_week,
        hour12: format.hour12,
    }
}

/// What the page draws.
pub fn view() -> Option<WidgetsView> {
    let taken = crate::edit::taken();
    with(|state| {
        let mut away = state.away.clone();
        let here = |id| is_out(state, id);
        let taken: Vec<_> = taken.into_iter().filter(|item| !here(item.id)).collect();
        away.extend(taken);
        let mut view = WidgetsView::new(
            &state.layout,
            &away,
            &state.taken_out,
            state.calendar.clone().unwrap_or_else(read_calendar),
            !crate::settings_write::not_all_known(),
        );
        let looks = looks(&state.layout.shown().items, state.area);
        for (item, look) in view.items.iter_mut().zip(looks) {
            item.look = look;
        }
        view
    })
}

/// Whether each of `items` can be read over the wallpaper where it is.
fn looks(items: &[PlacedWidget], area: Option<(Rect, f64)>) -> Vec<Option<WidgetLook>> {
    let Some((area, scale)) = area else {
        return Vec::new();
    };
    let surfaces: Vec<_> = items
        .iter()
        .map(|item| {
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
        })
        .collect();
    let corners: Vec<_> = surfaces
        .iter()
        .map(|surface| (surface.area.left, surface.area.top))
        .collect();
    let looks = crate::glass::widget_looks(surfaces);
    let drawn = |(on, (left, top)): (WidgetOn, (i32, i32))| {
        let own = |place: &Rect| on_page(place, (left, top), scale);
        WidgetLook {
            dark: on.look.tone.is_dark(),
            guard: on.look.guard.unwrap_or(0),
            help: on.look.help,
            names: on
                .names
                .iter()
                .map(|name| icon_behind(name, (left, top), scale))
                .collect(),
            alone: on.alone.iter().map(own).collect(),
        }
    };
    looks
        .into_iter()
        .zip(corners)
        .map(|(on, corner)| Some(drawn((on?, corner))))
        .collect()
}

/// The widgets whose tiles the dock shows, in their order: those that wait
/// for room on the desktop, or aren't on it, too.
pub fn docked_kinds() -> Vec<WidgetKind> {
    with(|state| {
        let layout = &state.layout;
        let docked = layout.shown().dock;
        let kind = |id: &u32| layout.items.iter().find(|item| item.id == *id);
        docked
            .iter()
            .filter_map(kind)
            .map(|item| item.kind)
            .collect()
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
/// for room or is put away with another Scene counts too: what it does goes
/// on, and what it kept stays. So does one Edit dock's Undo may have back.
fn out(kind: WidgetKind) -> bool {
    let taken = crate::edit::taken();
    with(|state| {
        let mut added = state.layout.items.iter().chain(&state.away).chain(&taken);
        added.any(|item| item.kind == kind)
    })
    .unwrap_or(false)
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
    let not = crate::edit::taken_elsewhere();
    let added = with(|state| {
        let (area, scale) = state.area?;
        let known = state.layout.items.iter().map(|item| item.id).max();
        let known = known.unwrap_or_default().max(state.layout.above);
        state.layout.above = take_numbers(known, 1);
        let number = again(&state.taken_out, kind, &not);
        let area = dip_size(area, scale);
        let added = state.layout.add_as(number, kind, size, area);
        save(state);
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
            save(state);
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
    save(state);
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
        let kind = state
            .layout
            .items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.kind);
        let removed = state.layout.remove(id);
        if removed {
            state.removed.extend(kind);
            settle_and_save(state);
        }
        removed
    })
    .unwrap_or(false);
    if removed {
        info!(id, "widgets: removed");
        crate::local::forget(id);
        crate::settings_write::never_again(id);
        stop_without_widget();
        refresh();
    }
}

/// Keep awake ends with its last widget: one that waits for room or is put
/// away goes on.
fn stop_without_widget() {
    let works = with(|state| {
        let away = |item: &PlacedWidget| item.kind == WidgetKind::KeepAwake;
        state.layout.works(WidgetKind::KeepAwake) || state.away.iter().any(away)
    });
    if !works.unwrap_or(false) {
        crate::keep_awake::stop("its widget was removed");
    }
}

/// Widget `id` is out, waits for room, is in the dock, or is put away with
/// another Scene.
fn is_out(state: &State, id: u32) -> bool {
    let mut all = state.layout.items.iter().chain(&state.away);
    all.any(|item| item.id == id)
}

/// Edit dock closed: the widgets that were only in the dock and are still
/// out of it do nothing any more. What the user wrote or set in them stays
/// for the next one of their kind ([`again`]).
pub fn gone_from_dock(taken: &[PlacedWidget]) {
    let gone: Vec<u32> = with(|state| {
        let gone = taken.iter().filter(|item| !is_out(state, item.id));
        let gone: Vec<_> = gone.copied().collect();
        state.removed.extend(gone.iter().map(|item| item.kind));
        gone.iter().map(|item| item.id).collect()
    })
    .unwrap_or_default();
    if gone.is_empty() {
        return;
    }
    info!(widgets = gone.len(), "widgets: gone with their tiles");
    for id in gone {
        crate::local::forget(id);
    }
    refresh();
}

/// Takes widget `id` out of the dock, where alone it was, outside Edit dock
/// or by its Undo: as [`gone_from_dock`], at once.
fn take_tile_away(id: u32) {
    let taken = with(|state| {
        let item = *state.layout.items.iter().find(|item| item.id == id)?;
        state.layout.remove(id);
        save_gone(state, &[item]);
        Some(item)
    })
    .flatten();
    let Some(item) = taken else {
        return;
    };
    // What Edit dock's Undo may still have back goes on until that closes.
    if !crate::edit::taken().iter().any(|item| item.id == id) {
        gone_from_dock(&[item]);
        stop_without_widget();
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

/// The widgets on the desktop as they are read, and whether any of each
/// can be seen, for F6.
pub fn in_reading_order() -> Vec<(u32, bool)> {
    let Some((items, area, scale)) = with(|state| {
        let (area, scale) = state.area?;
        // Before the first frame, locked or with the screen off.
        if !state.rest.shown || state.rest.resting() {
            return None;
        }
        Some((state.layout.shown().items, area, scale))
    })
    .flatten() else {
        return Vec::new();
    };
    let over = solid_frames();
    let places = items.iter().map(|item| (item.id, item.x, item.y));
    keys_route::in_reading_order(places.collect())
        .into_iter()
        .filter_map(|id| items.iter().find(|item| item.id == id))
        .map(|item| {
            let seen = !keys_route::hidden_by(&over, on_screen(item, area, scale));
            (item.id, seen)
        })
        .collect()
}

/// F6 brought the keyboard to widget `id`: its window takes it where it is,
/// under the apps, and its page puts focus on the widget. Returns whether
/// Windows agreed.
pub fn take_keys(app: &AppHandle, id: u32) -> bool {
    let Some(hwnd) = with(|state| state.hwnd).flatten() else {
        return false;
    };
    if !popup::take_foreground(hwnd) {
        warn!("widgets: Windows kept the keyboard elsewhere");
        return false;
    }
    let Some(window) = app.get_webview_window(LABEL) else {
        return false;
    };
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "widgets: the page could not take the keyboard");
    }
    if let Err(err) = KeysToWidget(id).emit_to(app, LABEL) {
        warn!(%err, "widgets: the page was not told of the keyboard");
    }
    true
}

/// The menu a widget opened from the keyboard closed: the keyboard goes
/// back to the widget.
pub fn refocus(id: u32) {
    if let Some(app) = with(|state| state.app.clone()).flatten() {
        take_keys(&app, id);
    }
}

/// Where `item` is, in physical pixels.
fn on_screen(item: &PlacedWidget, area: Rect, scale: f64) -> Rect {
    let (width, height) = item.size.dip();
    Rect {
        left: area.left + to_px(item.x, scale),
        top: area.top + to_px(item.y, scale),
        right: area.left + to_px(item.x + width, scale),
        bottom: area.top + to_px(item.y + height, scale),
    }
}

/// A widget's menu: the other two sizes, then "Remove widget".
pub fn open_menu(id: u32, keyboard: bool) {
    let Some((size, on, dock)) = with(|state| {
        let item = state.layout.items.iter().find(|item| item.id == id)?;
        let (area, scale) = state.area?;
        let widget = on_screen(item, area, scale);
        let on = crate::menu::Anchor::Desk {
            widget,
            area,
            scale,
        };
        let dock = if state.layout.docked(id) {
            crate::menu::DockRow::Unpin
        } else if item.kind.docks() {
            crate::menu::DockRow::Pin
        } else {
            crate::menu::DockRow::None
        };
        Some((item.size, on, dock))
    })
    .flatten() else {
        return;
    };
    crate::menu::open_widget_menu(id, on, size, dock, keyboard, move |choice| match choice {
        crate::menu::WidgetChoice::Size(size) => resize(id, size),
        crate::menu::WidgetChoice::Pin => set_docked(id, true),
        crate::menu::WidgetChoice::Unpin => set_docked(id, false),
        crate::menu::WidgetChoice::Remove => remove(id),
    });
}

/// A widget's tile in the dock: its menu beside the tile.
pub fn open_dock_menu(id: u32, anchor: crate::ipc::PxRect, keyboard: bool) {
    let found = with(|state| {
        let layout = &state.layout;
        let item = layout.items.iter().find(|item| item.id == id)?;
        let docked = layout.docked(id);
        docked.then(|| (item.kind, layout.is_only_docked(id)))
    });
    let Some((kind, only)) = found.flatten() else {
        return;
    };
    crate::menu::open_dock_widget_menu(id, anchor, keyboard, only, move |choice| match choice {
        // The one that was only in the dock is the one that comes out.
        crate::menu::DockWidgetChoice::Desktop => {
            add(kind);
        }
        crate::menu::DockWidgetChoice::Unpin => set_docked(id, false),
    });
}

/// Changes which widgets are in the dock and in what order, and tells Edit
/// dock how it was.
fn change_dock(made: Option<u32>, before: Vec<u32>, change: impl FnOnce(&mut WidgetLayout)) {
    let done = with(|state| {
        let mut taken = state.layout.only_docked();
        change(&mut state.layout);
        let after = state.layout.dock.clone();
        if after == before && made.is_none() {
            return None;
        }
        taken.retain(|item| !is_out(state, item.id));
        save_gone(state, &taken);
        let change = WidgetsChange {
            before,
            after,
            made,
            taken,
        };
        Some((state.scene, change))
    })
    .flatten();
    if let Some((scene, change)) = done {
        crate::edit::widgets_changed(scene, change);
        stop_without_widget();
        refresh();
    }
}

fn dock_now() -> Vec<u32> {
    with(|state| state.layout.dock.clone()).unwrap_or_default()
}

/// A new widget of `kind` in the dock, and only there.
fn add_docked(kind: WidgetKind) -> Option<u32> {
    let not = crate::edit::taken_elsewhere();
    let id = with(|state| {
        let known = state.layout.items.iter().map(|item| item.id).max();
        let known = known.unwrap_or_default().max(state.layout.above);
        state.layout.above = take_numbers(known, 1);
        let number = again(&state.taken_out, kind, &not);
        state.layout.add_docked(kind, number)
    })
    .flatten();
    if let Some(id) = id {
        info!(id, kind = kind.name(), "widgets: added to the dock");
    }
    id
}

/// Edit dock: a widget of `kind` goes in the dock, at place `to` among the
/// tiles that show or behind the last. One that is out already is the one,
/// else a new one, that is only there.
pub fn put_in_dock(kind: WidgetKind, to: Option<usize>) {
    if !kind.docks() {
        return;
    }
    let before = dock_now();
    let of_kind = |docked: bool| {
        with(|state| {
            let layout = &state.layout;
            let mut of_kind = layout.items.iter().filter(|item| item.kind == kind);
            let found = of_kind.rfind(|item| !docked || layout.docked(item.id));
            found.map(|item| item.id)
        })
        .flatten()
    };
    let mut made = None;
    let found = of_kind(true).or_else(|| of_kind(false)).or_else(|| {
        made = add_docked(kind);
        made
    });
    let Some(id) = found else {
        return;
    };
    change_dock(made, before, |layout| {
        layout.pin(id);
        if let Some(to) = to {
            layout.move_docked(id, to);
        }
    });
}

/// Edit dock: those of the dock's widgets that are `out` leave it. One that
/// is on the desktop stays there; one that isn't is gone.
pub fn take_out_of_dock(out: impl Fn(&PlacedWidget) -> bool) {
    change_dock(None, dock_now(), |layout| {
        let items = layout.items.clone();
        for item in items.iter().filter(|item| out(item)) {
            layout.unpin(item.id);
        }
    });
}

/// Edit dock: widget `id` goes to place `to` among the tiles that show.
pub fn move_in_dock(id: u32, to: usize) {
    change_dock(None, dock_now(), |layout| {
        layout.move_docked(id, to);
    });
}

/// Edit dock's Undo: the dock's widgets as they were before `change`.
pub fn take_back(change: &WidgetsChange) {
    // One put on the desktop since is the user's there.
    if let Some(id) = change.made
        && with(|state| state.layout.is_only_docked(id)).unwrap_or(false)
    {
        take_tile_away(id);
    }
    with(|state| {
        change.undo(&mut state.layout);
        save(state);
    });
    refresh();
}

/// Pins widget `id` to the dock or takes it out; the desktop widget stays.
/// One that was only in the dock goes with its tile.
fn set_docked(id: u32, docked: bool) {
    if !docked && with(|state| state.layout.is_only_docked(id)).unwrap_or(false) {
        take_tile_away(id);
        return;
    }
    let changed = with(|state| {
        let changed = if docked {
            state.layout.pin(id)
        } else {
            state.layout.unpin(id)
        };
        if changed {
            save(state);
        }
        changed
    })
    .unwrap_or(false);
    if changed {
        info!(id, docked, "widgets: dock pins changed");
        publish();
    }
}

fn save(state: &mut State) {
    save_gone(state, &[]);
}

/// Saves what is out, and with it that those in `gone` were taken out of the
/// dock: a crash or End task loses nothing they keep.
fn save_gone(state: &mut State, gone: &[PlacedWidget]) {
    let mut taken_out = std::mem::take(&mut state.taken_out);
    note_taken_out(&mut taken_out, gone, |id| is_out(state, id));
    state.taken_out.clone_from(&taken_out);
    let (scene, layout) = (state.scene, state.layout.clone());
    let number = state.changes.made(scene, &layout);
    crate::settings_write::change_then(
        "widgets",
        move |settings| {
            settings.taken_out = taken_out;
            settings.save_widgets(scene, layout);
        },
        move |saved| {
            if saved.is_ok() {
                SAVED.store(number, Ordering::SeqCst);
            }
        },
    );
}

/// The work area's size in DIP.
fn dip_size(area: Rect, scale: f64) -> (i32, i32) {
    (to_dip(area.width(), scale), to_dip(area.height(), scale))
}

/// `place` on the screen as a page says it whose left top corner is at
/// `corner`, on a screen of `scale`: left, top, right and bottom in DIP.
pub fn on_page(place: &Rect, corner: (i32, i32), scale: f64) -> [i32; 4] {
    let (left, top) = corner;
    [
        to_dip(place.left - left, scale),
        to_dip(place.top - top, scale),
        to_dip(place.right - left, scale),
        to_dip(place.bottom - top, scale),
    ]
}

/// What of an icon lies behind a surface whose left top corner is at `corner`,
/// as its page takes it.
pub fn icon_behind(name: &Named, corner: (i32, i32), scale: f64) -> IconBehind {
    let [left, top, right, bottom] = on_page(&name.area, corner, scale);
    IconBehind {
        left,
        top,
        right,
        bottom,
        colour: name.colour,
        strength: name.strength,
        seen: name.seen,
    }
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
            state.layout.shown().items.is_empty()
                && state.layout.waiting_items().is_empty()
                && !(state.layout.only_docked().iter())
                    .chain(&state.away)
                    .any(|item| item.kind.works_unseen()),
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
            .always_on_top(false)
            .on_page_load(|window, payload| {
                // A page that starts loading takes with it what the old
                // one said about where a file is taken; a loaded page can
                // have new windows under the widgets' (also after a
                // recycle), and Kaleo's drop target goes on them.
                let _ = window
                    .app_handle()
                    .run_on_main_thread(match payload.event() {
                        tauri::webview::PageLoadEvent::Started => {
                            crate::drag_hold::widgets_page_started
                        }
                        tauri::webview::PageLoadEvent::Finished => {
                            crate::drag_hold::widgets_look_again
                        }
                    });
            }),
    );
    let (window, hwnd) = match built {
        Ok(built) => built,
        Err(err) => {
            warn!(%err, "widgets: no window, so no widgets on the desktop");
            return;
        }
    };
    if let Err(err) = desktop_layer::keep_on_desktop(hwnd, sight_moved) {
        warn!(%err, "widgets: the window may rise over apps");
    }
    if let Err(err) = desktop_layer::place(hwnd, area) {
        warn!(%err, "widgets: the window was not placed");
    }
    crate::memory::match_level(app, &window);
    // A file dropped on Pinned files or on the File shelf: on Windows the
    // web view library's own target never heard it (KD-298).
    crate::drag_hold::take_widget_drops(app, &window, hwnd);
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
    // Kaleo's drop targets come off while the window is still there.
    crate::drag_hold::let_go_widgets();
    if let Some(window) = app.get_webview_window(LABEL)
        && let Err(err) = window.destroy()
    {
        warn!(%err, "widgets: the window was not closed");
    }
    info!("widgets: window closed, none out");
}

/// The page drew the widgets: the window shows, still at the bottom.
/// `by_clock` where the page says so without a frame: its window is hidden
/// until now, and may be given none (KD-600).
pub fn drawn(by_clock: bool) {
    let first = with(|state| {
        let first = !state.rest.shown;
        state.rest.shown = true;
        state.hwnd.filter(|_| first)
    })
    .flatten();
    if let Some(hwnd) = first {
        if by_clock {
            warn!("widgets: the page was given no frame, shown by its clock");
        }
        popup::show(hwnd);
        if let Some(area) = with(|state| state.area.map(|(area, _)| area)).flatten()
            && let Err(err) = desktop_layer::place(hwnd, area)
        {
            warn!(%err, "widgets: the window did not settle at the bottom");
        }
        info!("widgets: shown");
        // A page that has drawn has its windows.
        crate::drag_hold::widgets_look_again();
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

/// The widgets went up with the desktop, or down again (Win+D): what covers
/// them is looked at anew.
fn sight_moved() {
    with(|state| {
        if let Some(cover) = &state.cover {
            cover.look();
        }
    });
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

/// Starts what the widgets that are out need, and ends the rest: what is
/// kept for it (the games' times, the screen time) goes with its last
/// widget. Not while the user may have one this run doesn't know of, unless
/// they removed one of the kind.
fn tell_wanted(app: &AppHandle) {
    use crate::local::{claude, clips, exports, games, git, played, reference, ruler, usage};
    let known = !crate::settings_write::not_all_known();
    let removed = with(|state| state.removed.clone()).unwrap_or_default();
    let tell = |kinds: &[WidgetKind], hear: &dyn Fn(bool)| {
        if let Some(yes) = wanted(kinds, out, known, &removed) {
            hear(yes);
        }
    };
    tell(&[WidgetKind::RecentlyPlayed], &played::wanted);
    let games = [WidgetKind::GameLibrary, WidgetKind::SessionTimer];
    tell(&games, &games::wanted);
    let times = [WidgetKind::ScreenTime, WidgetKind::QuickLauncher];
    tell(&times, &usage::wanted);
    tell(&[WidgetKind::ClaudeCode], &claude::wanted);
    tell(&[WidgetKind::GitBranch], &git::wanted);
    let clipboard = [WidgetKind::ClipboardHistory];
    tell(&clipboard, &|yes| clips::wanted(app, yes));
    let exporting = [WidgetKind::ExportProgress];
    tell(&exporting, &|yes| exports::wanted(app, yes));
    tell(&[WidgetKind::Ruler], &ruler::wanted);
    // The user's own picture stays for the next widget, as a note's text.
    let picture = [WidgetKind::ReferenceImage];
    let kept = with(|state| again(&state.taken_out, WidgetKind::ReferenceImage, &[]).is_some());
    tell(&picture, &|yes| {
        if yes || !kept.unwrap_or(false) {
            reference::wanted(app, yes);
        } else {
            reference::rest(app);
        }
    });
    // The bell's list copies what Windows held for the widget only while
    // one is out; with the last one gone, what was held is dropped.
    tell(
        &[WidgetKind::Notifications],
        &crate::notifications::widget_wanted,
    );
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
    crate::calendar::needed(
        crate::calendar::For::Widgets,
        with(|state| crate::calendar::shown_by(&state.layout.items)).unwrap_or(false),
    );
    tell_wanted(&app);
    // The view above says where their texts are: one may lie under the Island.
    crate::island::names_heard();
    // The dock draws the pinned widgets' tiles, and has to be read with them.
    crate::tone::settle_dock(&app, Some(docked_kinds()));
    if let Err(err) = WidgetsChanged(view.clone()).emit_to(&app, crate::dock::LABEL) {
        warn!(%err, "widgets: the dock was not told");
    }
    crate::edit::changed();
    if app.get_webview_window(LABEL).is_none() {
        return;
    }
    if let Err(err) = WidgetsChanged(view).emit_to(&app, LABEL) {
        warn!(%err, "widgets: the page was not told");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_where_its_own_screen_has_it() {
        // One name on a screen at 150 percent left of the first one.
        let name = Rect {
            left: -1770,
            top: 330,
            right: -1650,
            bottom: 360,
        };
        assert_eq!(on_page(&name, (-1800, 300), 1.5), [20, 20, 100, 40]);
        assert_eq!(on_page(&name, (-1800, 300), 1.0), [30, 30, 150, 60]);
    }
}
