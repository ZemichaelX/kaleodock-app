//! Edit dock (KD-417): what its pages can ask for ([`win`] does it). The
//! rules are `kaleo_core::edit`.
//!
//! The panel (`src/edit`) asks what it shows with [`edit_view`], and again
//! on [`EditChanged`]. The dock's page (`src/dock/editing.tsx`) is edited
//! for as long as that panel is open.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

use crate::ipc::WidgetKind;
use crate::scenes::SceneName;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{
    apps_changing, attach, changed, ended, opened, scene_on, taken, taken_elsewhere,
    widgets_changed,
};

/// An app that is in the dock or can be.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EditApp {
    /// The same whether it is in the dock or not.
    pub id: String,
    pub name: String,
    /// The key of its icon: the dock's own, or one to ask for with
    /// `searchIcons`.
    pub icon: String,
    /// In the dock to stay. One that only runs isn't.
    pub pinned: bool,
}

/// What the panel shows.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EditView {
    /// Whose dock it is; `null` for the Desktop's.
    pub scene: Option<SceneName>,
    /// In the order they stand in: those pinned as the panel opened, then
    /// the rest A to Z.
    pub apps: Vec<EditApp>,
    /// The Start menu's list is read: `apps` is all of them.
    pub ready: bool,
    /// Every kind with a dock tile on offer.
    pub widgets: Vec<WidgetKind>,
    /// Those in the dock as the panel opened, in its order.
    pub first: Vec<WidgetKind>,
    /// Those in it now, one for each tile.
    pub docked: Vec<WidgetKind>,
    pub can_undo: bool,
}

/// What [`edit_view`] says is another now.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct EditChanged;

/// A tile of the panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EditTile {
    App { id: String },
    Widget { kind: WidgetKind },
}

/// Something in the dock with a minus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EditItem {
    App { key: String },
    Widget { id: u32 },
}

/// How far a drag of a tile out of the panel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum EditDragStep {
    Moved,
    Dropped,
    /// Esc, or Windows took the pointer: nothing changes.
    Cancelled,
}

/// A tile dragged out of the panel is over the dock, at `x`, `y` physical
/// pixels in its window. The dock's page draws it and a place for it; once
/// it is `dropped` there, the page puts it in with `editPut`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EditOver {
    pub tile: EditTile,
    /// An app's, said as it comes over the dock.
    pub name: Option<String>,
    pub icon: Option<String>,
    /// The app's own key, if it stands in the dock already: it moves.
    pub key: Option<String>,
    pub x: i32,
    pub y: i32,
    pub dropped: bool,
}

/// A tile dragged out of the panel came over the dock, moved, or left it
/// (`null`).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct EditDragged(pub Option<EditOver>);

#[cfg(windows)]
fn place(to: Option<u32>) -> Option<usize> {
    to.map(|to| usize::try_from(to).unwrap_or(usize::MAX))
}

/// What the panel shows; `null` while it is closed. Main thread, where the
/// widgets live, as all of these.
#[tauri::command]
#[specta::specta]
pub fn edit_view() -> Option<EditView> {
    #[cfg(windows)]
    {
        win::view()
    }
    #[cfg(not(windows))]
    None
}

/// A tile of the panel goes into the dock (`on`) or out of it. `to`: at
/// that place among the dock's apps, or among its widgets; without one an
/// app goes behind the last pinned one and a widget behind the last widget.
#[tauri::command]
#[specta::specta]
pub fn edit_put(tile: EditTile, on: bool, to: Option<u32>) {
    #[cfg(windows)]
    win::put(tile, on, place(to));
    #[cfg(not(windows))]
    drop((tile, on, to));
}

/// The minus on an app or a widget in the dock.
#[tauri::command]
#[specta::specta]
pub fn edit_take_out(item: EditItem) {
    #[cfg(windows)]
    win::take_out(item);
    #[cfg(not(windows))]
    drop(item);
}

/// A drag of a widget's tile in the dock ended: it goes to place `to` among
/// the tiles, or nothing moves.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
pub fn edit_move_widget<R: tauri::Runtime>(app: tauri::AppHandle<R>, id: u32, to: Option<u32>) {
    #[cfg(windows)]
    {
        crate::dock::dragging(&app, false);
        if let Some(to) = place(to) {
            crate::widgets::move_in_dock(id, to);
        }
    }
    #[cfg(not(windows))]
    let _ = (app, id, to);
}

/// Undo: the last change to this dock since the panel opened is taken back.
#[tauri::command]
#[specta::specta]
pub fn edit_undo() {
    #[cfg(windows)]
    win::undo();
}

/// A tile is dragged out of the panel, the pointer at `x`, `y` physical
/// pixels in its window.
#[tauri::command]
#[specta::specta]
pub fn edit_drag(tile: EditTile, x: i32, y: i32, step: EditDragStep) {
    #[cfg(windows)]
    win::drag(tile, x, y, step);
    #[cfg(not(windows))]
    drop((tile, x, y, step));
}

/// The keyboard goes on from the panel to the dock, or back.
#[tauri::command]
#[specta::specta]
pub fn edit_keys(to_dock: bool) {
    #[cfg(windows)]
    win::keys(to_dock);
    #[cfg(not(windows))]
    let _ = to_dock;
}

/// Esc in the dock while it is edited: the panel closes.
#[tauri::command]
#[specta::specta]
pub fn edit_close() {
    #[cfg(windows)]
    crate::panel::close_edit("Esc in the dock");
}
