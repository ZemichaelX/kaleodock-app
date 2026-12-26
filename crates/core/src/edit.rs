//! Edit dock (KD-417): the list of apps the panel shows, and Undo.
//!
//! Every change is saved as it is made, as from the dock's own menus; what
//! is kept here is only for as long as the panel is open.

use std::collections::HashSet;

use crate::apps::PinnedApp;
use crate::scenes::SceneId;
use crate::widgets::{PlacedWidget, WidgetKind, WidgetLayout};

/// The panel's width, in DIP.
pub const WIDTH_DIP: f64 = 720.0;
/// And its most height.
pub const HEIGHT_DIP: f64 = 460.0;

/// The panel's height, in DIP: it opens at it and keeps it. `beside` is the
/// room next to the dock, `work` the work area's height: it takes at most
/// 60% of that, so what is behind stays in sight.
#[must_use]
pub fn height_dip(beside: f64, work: Option<i32>) -> f64 {
    let part = work.map_or(f64::MAX, |work| f64::from(work) * 0.6);
    HEIGHT_DIP.min(beside).min(part).max(0.0).floor()
}

/// The dock's apps as they were before a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppsBefore {
    pub pins: Vec<PinnedApp>,
    /// Every app in the dock by key, those that only run too.
    pub order: Vec<String>,
}

/// What a change did to the widgets in the dock.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WidgetsChange {
    /// The dock's before and after it, by id.
    pub before: Vec<u32>,
    pub after: Vec<u32>,
    /// The widget made for it, if none was out.
    pub made: Option<u32>,
    /// Those that were only in the dock, and went with it.
    pub taken: Vec<PlacedWidget>,
}

impl WidgetsChange {
    /// Puts `layout`'s dock back as it was before. What came or went there
    /// some other way since stays so. The widget it made isn't taken away
    /// here: that is a removal, with all that goes with one.
    pub fn undo(&self, layout: &mut WidgetLayout) {
        for item in &self.taken {
            layout.bring(*item);
        }
        let now = std::mem::take(&mut layout.dock);
        let gone = |id: &u32| self.after.contains(id) && !now.contains(id);
        let mut dock: Vec<u32> = self.before.iter().filter(|id| !gone(id)).copied().collect();
        let since = |id: &&u32| !self.after.contains(id) && !self.before.contains(id);
        dock.extend(now.iter().filter(since));
        layout.dock = dock;
        layout.tidy();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Apps(AppsBefore),
    Widgets(WidgetsChange),
}

/// What the panel keeps while it is open.
#[derive(Debug, Default)]
pub struct Session {
    /// The Scene whose dock it shows; `None` for the Desktop.
    place: Option<SceneId>,
    /// The apps pinned when it opened, or when this Scene came, by key in
    /// the dock's order. They stand first for as long as it is open.
    first_apps: Vec<String>,
    /// The same of the widgets.
    first_widgets: Vec<WidgetKind>,
    /// Every app seen pinned since: one taken out can be put back also when
    /// the Start menu doesn't list it.
    known: Vec<PinnedApp>,
    /// The widgets that were only in the dock and were taken out of it. They
    /// go for good once it closes: Undo has them back with what they keep.
    taken: Vec<PlacedWidget>,
    /// Oldest first. Those of a Scene put away wait until it is on again.
    done: Vec<(Option<SceneId>, Change)>,
}

impl Session {
    #[must_use]
    pub fn new(
        place: Option<SceneId>,
        first_apps: Vec<String>,
        first_widgets: Vec<WidgetKind>,
    ) -> Self {
        Self {
            place,
            first_apps,
            first_widgets,
            ..Self::default()
        }
    }

    #[must_use]
    pub const fn place(&self) -> Option<SceneId> {
        self.place
    }

    #[must_use]
    pub fn first_apps(&self) -> &[String] {
        &self.first_apps
    }

    #[must_use]
    pub fn first_widgets(&self) -> &[WidgetKind] {
        &self.first_widgets
    }

    #[must_use]
    pub fn known(&self) -> &[PinnedApp] {
        &self.known
    }

    /// Every widget that went with its tile since, those that are back too.
    #[must_use]
    pub fn taken(&self) -> &[PlacedWidget] {
        &self.taken
    }

    /// Another Scene is on: its dock is the one that is edited now.
    pub fn show(
        &mut self,
        place: Option<SceneId>,
        first_apps: Vec<String>,
        first_widgets: Vec<WidgetKind>,
    ) {
        self.place = place;
        self.first_apps = first_apps;
        self.first_widgets = first_widgets;
    }

    /// Something in the dock of `place` was changed.
    pub fn made(&mut self, place: Option<SceneId>, change: Change) {
        if let Change::Apps(before) = &change {
            for pin in &before.pins {
                let key = pin.identity.key();
                if !self.known.iter().any(|known| known.identity.key() == key) {
                    self.known.push(pin.clone());
                }
            }
        }
        if let Change::Widgets(change) = &change {
            let known = |id| self.taken.iter().any(|item| item.id == id);
            let new: Vec<_> = change.taken.iter().filter(|item| !known(item.id)).collect();
            self.taken.extend(new);
        }
        self.done.push((place, change));
    }

    /// Whether Undo has something to take back in the dock that is shown.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.done.iter().any(|(place, _)| *place == self.place)
    }

    /// The last change to the dock that is shown, to be taken back now.
    pub fn undo(&mut self) -> Option<(Option<SceneId>, Change)> {
        let last = self
            .done
            .iter()
            .rposition(|(place, _)| *place == self.place)?;
        Some(self.done.remove(last))
    }
}

/// An app that can be in the dock, from wherever it is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its name for the panel, the same in the dock and out of it.
    pub id: String,
    pub name: String,
    /// Lower case and without accents ([`crate::search::fold`]).
    pub folded: String,
    /// The key of its icon.
    pub icon: String,
    pub pinned: bool,
}

/// The panel's apps, each once: those of `first` in that order, then the
/// rest A to Z. `all` may name one more than once, the surest first.
#[must_use]
pub fn in_order(all: Vec<Listed>, first: &[String]) -> Vec<Listed> {
    let mut seen = HashSet::new();
    let (mut front, mut rest): (Vec<_>, Vec<_>) = all
        .into_iter()
        .filter(|app| seen.insert(app.id.clone()))
        .partition(|app| first.contains(&app.id));
    front.sort_by_key(|app| first.iter().position(|id| *id == app.id));
    rest.sort_by(|a, b| a.folded.cmp(&b.folded).then_with(|| a.id.cmp(&b.id)));
    front.append(&mut rest);
    front
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::{Identity, Launch};
    use crate::widgets::WidgetSize;

    fn pin(name: &str) -> PinnedApp {
        PinnedApp {
            name: name.to_owned(),
            identity: Identity {
                aumid: Some(name.to_owned()),
                exe: None,
            },
            launch: Launch::AppsFolder {
                aumid: name.to_owned(),
            },
        }
    }

    fn apps(names: &[&str]) -> Change {
        Change::Apps(AppsBefore {
            pins: names.iter().map(|name| pin(name)).collect(),
            order: names.iter().map(|name| pin(name).identity.key()).collect(),
        })
    }

    fn listed(id: &str, name: &str, pinned: bool) -> Listed {
        Listed {
            id: id.to_owned(),
            name: name.to_owned(),
            folded: crate::search::fold(name),
            icon: id.to_owned(),
            pinned,
        }
    }

    const AREA: (i32, i32) = (1536, 800);

    #[test]
    #[allow(clippy::float_cmp, reason = "whole numbers")]
    fn it_is_never_taller_than_its_room_or_three_fifths_of_the_work_area() {
        assert_eq!(height_dip(900.0, Some(1000)), 460.0);
        assert_eq!(height_dip(900.0, Some(700)), 420.0);
        assert_eq!(height_dip(300.5, Some(700)), 300.0);
        assert_eq!(height_dip(900.0, None), 460.0);
    }

    #[test]
    fn undo_takes_back_the_last_change_first() {
        let mut session = Session::new(None, Vec::new(), Vec::new());
        assert!(!session.can_undo());
        assert_eq!(session.undo(), None);
        session.made(None, apps(&["Mail"]));
        session.made(None, apps(&["Mail", "Notes"]));
        assert!(session.can_undo());
        assert_eq!(session.undo(), Some((None, apps(&["Mail", "Notes"]))));
        assert_eq!(session.undo(), Some((None, apps(&["Mail"]))));
        assert!(!session.can_undo());
    }

    #[test]
    fn undo_is_of_the_dock_that_is_shown() {
        let mut session = Session::new(Some(SceneId::Code), Vec::new(), Vec::new());
        session.made(Some(SceneId::Code), apps(&["Mail"]));
        session.show(Some(SceneId::Chill), vec!["aumid:tunes".into()], Vec::new());
        assert_eq!(session.first_apps(), ["aumid:tunes"]);
        assert!(!session.can_undo(), "nothing changed in Chill's yet");
        session.made(Some(SceneId::Chill), apps(&["Tunes"]));
        session.show(Some(SceneId::Code), Vec::new(), Vec::new());
        assert_eq!(
            session.undo(),
            Some((Some(SceneId::Code), apps(&["Mail"]))),
            "not Chill's, which was later"
        );
        assert!(!session.can_undo());
    }

    #[test]
    fn an_app_taken_out_is_still_known() {
        let mut session = Session::new(None, Vec::new(), Vec::new());
        session.made(None, apps(&["Mail", "Notes"]));
        session.made(None, apps(&["Notes"]));
        let known: Vec<&str> = session
            .known()
            .iter()
            .map(|app| app.name.as_str())
            .collect();
        assert_eq!(known, ["Mail", "Notes"]);
    }

    #[test]
    fn those_in_the_dock_come_first_then_a_to_z() {
        let all = vec![
            listed("tunes", "Tunes", true),
            listed("mail", "Mail", true),
            listed("zip", "Zip", false),
            listed("ete", "\u{c9}t\u{e9}", false),
            listed("mail", "Mail", false),
            listed("anvil", "anvil", false),
        ];
        let ids = |list: Vec<Listed>| list.into_iter().map(|app| app.id).collect::<Vec<_>>();
        let first = ["mail".to_owned(), "tunes".to_owned()];
        let order = ["mail", "tunes", "anvil", "ete", "zip"];
        assert_eq!(ids(in_order(all.clone(), &first)), order);
        // Pressed since, none of them moves.
        let mut pressed = all;
        pressed[1].pinned = false;
        pressed[2].pinned = true;
        assert_eq!(ids(in_order(pressed, &first)), order);
    }

    #[test]
    fn a_widgets_change_is_taken_back() {
        let mut layout = WidgetLayout::default();
        for kind in [WidgetKind::Clock, WidgetKind::Cpu, WidgetKind::Weather] {
            let id = layout.add(kind, WidgetSize::S, AREA).id();
            layout.pin(id);
        }
        let ids = layout.dock.clone();
        // The middle one goes.
        layout.unpin(ids[1]);
        let change = WidgetsChange {
            before: ids.clone(),
            after: layout.dock.clone(),
            ..WidgetsChange::default()
        };
        change.undo(&mut layout);
        assert_eq!(layout.dock, ids, "back in its own place");
    }

    #[test]
    fn what_went_with_its_tile_is_known_until_it_closes() {
        let mut layout = WidgetLayout::default();
        layout.add_docked(WidgetKind::Cpu);
        let change = || {
            Change::Widgets(WidgetsChange {
                taken: layout.only_docked(),
                ..WidgetsChange::default()
            })
        };
        let mut session = Session::new(None, Vec::new(), Vec::new());
        session.made(None, change());
        assert!(session.undo().is_some());
        session.made(None, change());
        assert_eq!(session.taken(), layout.only_docked());
    }

    #[test]
    fn one_that_was_only_in_the_dock_is_back_as_it_was() {
        let mut layout = WidgetLayout::default();
        let cpu = layout.add_docked(WidgetKind::Cpu);
        let weather = layout.add_docked(WidgetKind::Weather);
        let before = layout.clone();
        let taken = layout.only_docked();
        for id in cpu.iter().chain(&weather) {
            layout.unpin(*id);
        }
        assert_eq!(layout.items, []);
        let change = WidgetsChange {
            before: before.dock.clone(),
            taken,
            ..WidgetsChange::default()
        };
        change.undo(&mut layout);
        assert_eq!(layout, before);
        // Once more changes nothing.
        change.undo(&mut layout);
        assert_eq!(layout, before);
    }

    #[test]
    fn what_changed_elsewhere_since_stays() {
        let mut layout = WidgetLayout::default();
        for kind in [WidgetKind::Clock, WidgetKind::Cpu, WidgetKind::Weather] {
            let id = layout.add(kind, WidgetSize::S, AREA).id();
            layout.pin(id);
        }
        let ids = layout.dock.clone();
        layout.unpin(ids[2]);
        let change = WidgetsChange {
            before: ids.clone(),
            after: layout.dock.clone(),
            ..WidgetsChange::default()
        };
        // Removed on the desktop, and another one pinned from the library.
        layout.remove(ids[0]);
        let new = layout.add(WidgetKind::Battery, WidgetSize::S, AREA).id();
        layout.pin(new);
        change.undo(&mut layout);
        assert_eq!(layout.dock, [ids[1], ids[2], new]);
    }
}
