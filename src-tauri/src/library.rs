//! The widget library (Settings > Widgets, Figma 657:92455): what the
//! widget registry (`kaleo_core::widgets`) can draw, what is out now, and
//! adding one. It only reads the registry; a widget's own code is its
//! lane's.
//!
//! The page asks again whenever the settings were saved
//! ([`crate::settings_window::SettingsChanged`]): the widgets are in there.

use kaleo_core::widgets::WidgetKind as Kind;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::ipc::{WidgetKind, WidgetsView};

/// A kind the app can draw.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LibraryWidget {
    pub kind: WidgetKind,
    pub name: String,
    /// It has a dock tile.
    pub docks: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    /// Every kind on offer, in the registry's order.
    pub widgets: Vec<LibraryWidget>,
    /// The widgets that are out now.
    pub out: WidgetsView,
}

/// Where a widget goes: the desktop at a size, or the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LibraryPlace {
    S,
    M,
    L,
    Dock,
}

/// What became of an added widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LibraryAdded {
    /// It is out, on the desktop or in the dock, as asked.
    Placed,
    /// No place on the desktop is free for it: it is in the view's
    /// `waiting`.
    Waiting,
    NotAdded,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn registry() -> Vec<LibraryWidget> {
    Kind::ALL
        .into_iter()
        .filter(|kind| kind.offered())
        .map(|kind| LibraryWidget {
            kind: kind.into(),
            name: kind.name().to_owned(),
            docks: kind.docks(),
        })
        .collect()
}

/// Every kind on offer that has a dock tile, for Edit dock.
#[cfg(windows)]
pub fn docking() -> Vec<WidgetKind> {
    let docks = registry().into_iter().filter(|widget| widget.docks);
    docks.map(|widget| widget.kind).collect()
}

/// The registry's own kind for the one the page names, if it is on offer.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn kind_of(kind: WidgetKind) -> Option<Kind> {
    Kind::ALL
        .into_iter()
        .find(|known| known.offered() && WidgetKind::from(*known) == kind)
}

/// Runs on the main thread, where the widgets' state lives.
#[tauri::command]
#[specta::specta]
pub fn read_library() -> Option<LibraryView> {
    #[cfg(windows)]
    {
        Some(LibraryView {
            widgets: registry(),
            out: crate::widgets::view()?,
        })
    }
    #[cfg(not(windows))]
    None
}

/// Puts a widget on the desktop, or in the dock. Main thread, as above.
#[tauri::command]
#[specta::specta]
pub fn add_from_library(kind: WidgetKind, place: LibraryPlace) -> LibraryAdded {
    #[cfg(windows)]
    {
        use kaleo_core::widgets::{Added, WidgetSize};
        let Some(kind) = kind_of(kind) else {
            return LibraryAdded::NotAdded;
        };
        let added = match place {
            LibraryPlace::S => crate::widgets::add_sized(kind, WidgetSize::S),
            LibraryPlace::M => crate::widgets::add_sized(kind, WidgetSize::M),
            LibraryPlace::L => crate::widgets::add_sized(kind, WidgetSize::L),
            LibraryPlace::Dock if crate::widgets::add_to_dock(kind) => {
                return LibraryAdded::Placed;
            }
            LibraryPlace::Dock => None,
        };
        match added {
            Some(Added::Placed(_)) => LibraryAdded::Placed,
            Some(Added::Waiting(_)) => LibraryAdded::Waiting,
            None => LibraryAdded::NotAdded,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (kind, place);
        LibraryAdded::NotAdded
    }
}

/// Removes a widget that waits for space, and stops what it does. Only one
/// that waits: the others are removed where they are seen.
#[tauri::command]
#[specta::specta]
pub fn remove_waiting(id: u32) {
    #[cfg(windows)]
    if crate::widgets::view().is_some_and(|out| out.waiting.iter().any(|one| one.id == id)) {
        crate::widgets::remove(id);
    }
    #[cfg(not(windows))]
    let _ = id;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_on_offer_is_listed_and_can_be_added() {
        let listed = registry();
        let offered: Vec<Kind> = Kind::ALL.into_iter().filter(|k| k.offered()).collect();
        assert_eq!(listed.len(), offered.len());
        for (widget, kind) in listed.iter().zip(offered) {
            assert_eq!(kind_of(widget.kind), Some(kind));
            assert_eq!(widget.name, kind.name());
        }
    }

    #[test]
    fn a_kind_held_back_cant_be_added() {
        for kind in Kind::ALL.into_iter().filter(|kind| !kind.offered()) {
            assert_eq!(kind_of(kind.into()), None);
        }
    }

    #[test]
    fn the_page_names_places_in_small_letters() -> serde_json::Result<()> {
        assert_eq!(
            serde_json::from_str::<LibraryPlace>("\"s\"")?,
            LibraryPlace::S
        );
        assert_eq!(
            serde_json::from_str::<LibraryPlace>("\"dock\"")?,
            LibraryPlace::Dock
        );
        Ok(())
    }
}
