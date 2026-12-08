//! The one typed contract between the core and the UI.
//!
//! Commands (UI asks) and events (core tells) are declared here and nowhere
//! else. `src/ipc/bindings.ts` is generated from this file; a test fails if
//! it is out of date. Regenerate with `pnpm ipc`.

use std::sync::Mutex;

use kaleo_core::appbar::Edge;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow};
use tauri_specta::{Builder, Event, collect_commands, collect_events};

use crate::menu;

/// Screen edge, as the UI sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DockEdge {
    Bottom,
    Top,
    Left,
    Right,
}

impl From<Edge> for DockEdge {
    fn from(edge: Edge) -> Self {
        match edge {
            Edge::Bottom => Self::Bottom,
            Edge::Top => Self::Top,
            Edge::Left => Self::Left,
            Edge::Right => Self::Right,
        }
    }
}

/// Where the dock sits. The UI lays itself out from this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockPlacement {
    pub edge: DockEdge,
}

/// Sent whenever the placement changes (display change, Explorer restart).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, Event)]
pub struct DockPlacementChanged(pub DockPlacement);

/// The core's copy of the placement: the single source of truth.
pub struct PlacementState(pub Mutex<DockPlacement>);

impl Default for PlacementState {
    fn default() -> Self {
        Self(Mutex::new(DockPlacement {
            edge: DockEdge::Bottom,
        }))
    }
}

/// Updates the placement and tells the UI, only if it changed.
pub fn publish_placement<R: Runtime>(app: &AppHandle<R>, placement: DockPlacement) {
    let state = app.state::<PlacementState>();
    let Ok(mut current) = state.0.lock() else {
        return;
    };
    if *current != placement {
        *current = placement;
        let _ = DockPlacementChanged(placement).emit(app);
    }
}

/// The pointer entered (`true`) or left (`false`) the dock.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn set_dock_active<R: Runtime>(app: AppHandle<R>, active: bool) {
    crate::memory::set_active(&app, active);
}

/// The UI painted its first frame: the dock is visible. Logged as the
/// startup metric that CI reads.
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn dock_ready<R: Runtime>(app: AppHandle<R>) {
    // Idle from the start: memory goes Low unless the pointer arrives.
    crate::memory::set_active(&app, false);
    if let Some(ms) = crate::startup_age_ms() {
        tracing::info!(dock_visible_ms = ms, "startup");
    } else {
        tracing::info!("startup: dock visible");
    }
}

#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn get_dock_placement(state: State<'_, PlacementState>) -> DockPlacement {
    state.0.lock().map_or(
        DockPlacement {
            edge: DockEdge::Bottom,
        },
        |placement| *placement,
    )
}

/// Opens the dock's right-click menu (a native menu, no extra web view).
#[tauri::command]
#[specta::specta]
#[allow(clippy::needless_pass_by_value)] // Tauri passes command arguments by value.
fn open_dock_menu<R: Runtime>(window: WebviewWindow<R>) {
    menu::popup(&window);
}

pub fn builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            dock_ready::<tauri::Wry>,
            get_dock_placement,
            open_dock_menu::<tauri::Wry>,
            set_dock_active::<tauri::Wry>,
        ])
        .events(collect_events![DockPlacementChanged])
}

#[cfg(test)]
mod tests {
    use specta_typescript::Typescript;

    use super::*;

    const BINDINGS_PATH: &str = "../src/ipc/bindings.ts";

    fn typescript() -> Typescript {
        Typescript::default()
            .header("// Generated from src-tauri/src/ipc.rs by `pnpm ipc`. Do not edit.\n")
    }

    #[test]
    #[ignore = "writes the file; run with `pnpm ipc`"]
    fn write_ipc_bindings() -> Result<(), Box<dyn std::error::Error>> {
        builder().export(typescript(), BINDINGS_PATH)?;
        Ok(())
    }

    #[test]
    fn ipc_bindings_are_current() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let fresh = dir.path().join("bindings.ts");
        builder().export(typescript(), &fresh)?;
        let committed = std::fs::read_to_string(BINDINGS_PATH)?;
        let fresh = std::fs::read_to_string(fresh)?;
        assert!(
            committed.replace("\r\n", "\n") == fresh.replace("\r\n", "\n"),
            "src/ipc/bindings.ts is out of date: run `pnpm ipc`"
        );
        Ok(())
    }
}
