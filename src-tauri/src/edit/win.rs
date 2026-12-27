//! Edit dock on Windows: what is open, and each of its changes.
//!
//! Every change is made and saved by whoever owns what changes, as from
//! the dock's menus: the apps' service the pins, `widgets` the widgets.
//! Both tell this one how it was before, for Undo.

use std::sync::{Mutex, OnceLock};

use kaleo_core::apps::PinnedApp;
use kaleo_core::edit::{AppsBefore, Change, Session, WidgetsChange, in_order};
use kaleo_core::scenes::SceneId;
use kaleo_core::widgets::PlacedWidget;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};

use super::{
    EditApp, EditChanged, EditDragStep, EditDragged, EditItem, EditOver, EditTile, EditView,
};
use crate::ipc::{APPS, ICONS};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// While the panel is open.
static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// The tile dragged out of the panel is over the dock now.
static OVER: Mutex<bool> = Mutex::new(false);

/// From now on the pages can be told.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

fn with<T>(work: impl FnOnce(&mut Session) -> T) -> Option<T> {
    let mut session = SESSION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    session.as_mut().map(work)
}

/// The panel opens. Main thread.
pub fn opened() {
    let pinned = APPS.lock().map_or_else(
        |_| Vec::new(),
        |apps| {
            let pinned = apps.iter().filter(|app| app.pinned);
            pinned.map(|app| app.key.clone()).collect()
        },
    );
    let session = Session::new(crate::scenes::on(), pinned, crate::widgets::docked_kinds());
    if let Ok(mut open) = SESSION.lock() {
        *open = Some(session);
    }
}

/// The panel is off the screen: what it kept goes. Main thread.
pub fn ended() {
    let closed = SESSION.lock().ok().and_then(|mut open| open.take());
    leave_dock();
    if let Some(session) = closed {
        crate::widgets::gone_from_dock(session.taken());
    }
}

/// The widgets taken out of the dock that Undo may have back: what they keep
/// stays until the panel closes.
pub fn taken() -> Vec<PlacedWidget> {
    with(|session| session.taken().to_vec()).unwrap_or_default()
}

/// Of those, the ones that belong to a Scene that isn't on now.
pub fn taken_elsewhere() -> Vec<u32> {
    with(|session| session.taken_elsewhere()).unwrap_or_default()
}

/// Another Scene is on, with these pinned apps: its dock is the one that is
/// edited now. Main thread, once its widgets are out.
pub fn scene_on(scene: Option<SceneId>, pins: &[PinnedApp]) {
    let apps = pins.iter().map(|pin| pin.identity.key()).collect();
    let widgets = crate::widgets::docked_kinds();
    if with(|session| session.show(scene, apps, widgets)).is_some() {
        info!("edit dock: another Scene's dock");
        changed();
    }
}

/// The apps or the widgets changed: the panel asks again what it shows.
pub fn changed() {
    if with(|_| ()).is_some()
        && let Some(app) = APP.get()
        && let Err(err) = EditChanged.emit(app)
    {
        warn!(%err, "edit dock: the panel was not told");
    }
}

/// The user changes the pinned apps of `place` or their order: as they
/// were. The apps' thread.
pub fn apps_changing(place: Option<SceneId>, before: AppsBefore) {
    with(|session| session.made(place, Change::Apps(before)));
}

/// The widgets in the dock of `place` were changed. Main thread.
pub fn widgets_changed(place: Option<SceneId>, change: WidgetsChange) {
    with(|session| session.made(place, Change::Widgets(change)));
}

/// What the panel shows. `None` while it is closed. Main thread.
pub fn view() -> Option<EditView> {
    let (scene, first, first_widgets, known, can_undo) = with(|session| {
        (
            session.place(),
            session.first_apps().to_vec(),
            session.first_widgets().to_vec(),
            session.known().to_vec(),
            session.can_undo(),
        )
    })?;
    let (listed, ready) = crate::search::listed(&known);
    let first: Vec<String> = first.iter().map(|key| crate::search::id_of(key)).collect();
    let apps = in_order(listed, &first).into_iter().map(|app| EditApp {
        id: app.id,
        name: app.name,
        icon: app.icon,
        pinned: app.pinned,
    });
    Some(EditView {
        scene: scene.map(Into::into),
        apps: apps.collect(),
        ready,
        widgets: crate::library::docking(),
        first: first_widgets.into_iter().map(Into::into).collect(),
        docked: crate::widgets::docked_kinds()
            .into_iter()
            .map(Into::into)
            .collect(),
        can_undo,
    })
}

/// A tile of the panel was pressed, or let go over the dock at place `to`:
/// it goes in (`on`) or out. Main thread.
pub fn put(tile: EditTile, on: bool, to: Option<usize>) {
    match tile {
        EditTile::App { id } if on => {
            let known = with(|session| session.known().to_vec()).unwrap_or_default();
            if let Some(app) = crate::search::to_put_in(&id, &known) {
                info!(?to, "edit dock: an app goes in");
                crate::apps::put_in(app, to);
            } else {
                debug!("edit dock: that app is no longer known");
            }
        }
        EditTile::App { id } => {
            let pinned = APPS.lock().map_or_else(
                |_| Vec::new(),
                |apps| {
                    let pinned = apps.iter().filter(|app| app.pinned);
                    pinned.map(|app| app.key.clone()).collect::<Vec<_>>()
                },
            );
            for key in pinned {
                if crate::search::id_of(&key) == id {
                    take_out(EditItem::App { key });
                }
            }
        }
        EditTile::Widget { kind } => {
            let Some(kind) = crate::library::kind_of(kind) else {
                return;
            };
            info!(kind = kind.name(), on, ?to, "edit dock: a widget");
            if on {
                crate::widgets::put_in_dock(kind, to);
            } else {
                crate::widgets::take_out_of_dock(|item| item.kind == kind);
            }
        }
    }
}

/// The minus on something in the dock. Main thread.
pub fn take_out(item: EditItem) {
    match item {
        EditItem::App { key } => {
            info!("edit dock: an app goes out");
            crate::apps::unpin(crate::scenes::on(), key);
        }
        EditItem::Widget { id } => {
            info!(id, "edit dock: a widget goes out");
            crate::widgets::take_out_of_dock(|item| item.id == id);
        }
    }
}

/// Takes the last change back. Main thread.
pub fn undo() {
    let Some((place, change)) = with(Session::undo).flatten() else {
        debug!("edit dock: nothing to take back");
        return;
    };
    info!(?place, "edit dock: undo");
    match change {
        Change::Apps(before) => crate::apps::take_back(place, before),
        Change::Widgets(change) => crate::widgets::take_back(&change),
    }
    changed();
}

/// A tile is dragged out of the panel, the pointer at `x`, `y` physical
/// pixels in its window. Over the dock, the dock's page is told and shows
/// where it would land; on the drop it says where it did ([`put`]). Main
/// thread.
pub fn drag(tile: EditTile, x: i32, y: i32, step: EditDragStep) {
    let over = crate::panel::edit_window()
        .map(|panel| (panel.left.saturating_add(x), panel.top.saturating_add(y)))
        .filter(|&(x, y)| step != EditDragStep::Cancelled && crate::dock::takes_pointer(x, y))
        .zip(crate::dock::geometry());
    let Some(((x, y), dock)) = over else {
        leave_dock();
        return;
    };
    let dropped = step == EditDragStep::Dropped;
    let was_over = OVER
        .lock()
        .is_ok_and(|mut over| std::mem::replace(&mut *over, !dropped));
    // Its picture only as it comes: the page keeps it.
    let Picture { name, icon, key } = match &tile {
        EditTile::App { id } if !was_over => {
            let known = with(|session| session.known().to_vec()).unwrap_or_default();
            picture(id, &known)
        }
        _ => Picture::default(),
    };
    tell(Some(EditOver {
        tile,
        name,
        icon,
        key,
        x: x - dock.window.left,
        y: y - dock.window.top,
        dropped,
    }));
}

/// An app as the dock's page draws it.
#[derive(Default)]
struct Picture {
    name: Option<String>,
    icon: Option<String>,
    /// Its own in the dock, if it stands there.
    key: Option<String>,
}

fn picture(id: &str, known: &[PinnedApp]) -> Picture {
    let (listed, _) = crate::search::listed(known);
    let Some(app) = listed.into_iter().find(|app| app.id == id) else {
        return Picture::default();
    };
    let icon = ICONS.lock().ok().and_then(|icons| {
        let icon = icons.iter().find(|icon| icon.key == app.icon)?;
        Some(icon.url.clone())
    });
    let shown: Vec<String> = APPS.lock().map_or_else(
        |_| Vec::new(),
        |apps| apps.iter().map(|app| app.key.clone()).collect(),
    );
    Picture {
        name: Some(app.name),
        icon: icon.or_else(|| crate::search::icon(&app.icon)),
        key: shown
            .into_iter()
            .find(|key| crate::search::id_of(key) == id),
    }
}

fn leave_dock() {
    let was_over = OVER.lock().is_ok_and(|mut over| std::mem::take(&mut *over));
    if was_over {
        tell(None);
    }
}

fn tell(over: Option<EditOver>) {
    if let Some(app) = APP.get()
        && let Err(err) = EditDragged(over).emit_to(app, crate::dock::LABEL)
    {
        warn!(%err, "edit dock: the dock was not told of the drag");
    }
}

/// The keyboard goes to the dock, or back to the panel. Main thread.
pub fn keys(to_dock: bool) {
    let Some(app) = APP.get().filter(|_| with(|_| ()).is_some()) else {
        return;
    };
    if to_dock {
        crate::shortcut::keys_to_first_app(app);
    } else {
        crate::panel::focus_edit();
    }
}
