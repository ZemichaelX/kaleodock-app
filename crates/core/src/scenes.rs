//! Scenes: seven saved setups for the whole desk (docs/decisions.md). Each
//! keeps its own pinned apps and its own widgets, on the desktop and in the
//! dock, and says whether it wants Do Not Disturb. Pure logic; the app
//! applies what is on (`src-tauri/src/scenes.rs`).
//!
//! What is on screen is always `Settings::apps` and `Settings::widgets`, so
//! nothing else needs to know about Scenes: a change made while a Scene is
//! on is that Scene's. [`Settings::switch_scene`] puts them away under the
//! Scene that was on (or as the user's own Desktop) and takes out the next
//! one's, in one step and one write, so a crash between two never mixes
//! them.
//!
//! Wallpaper, glass style and the light or dark setting join a [`Scene`]
//! with the parts of the app that apply them.

pub mod auto;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::apps::PinnedApp;
use crate::settings::Settings;
use crate::widgets::{PlacedWidget, WidgetKind, WidgetLayout, WidgetSize};
use auto::{Back, When};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SceneId {
    Focus,
    Game,
    Stream,
    Chill,
    Night,
    Code,
    Create,
}

impl SceneId {
    /// In the order of their keys, Alt+1 to Alt+7.
    pub const ALL: [Self; 7] = [
        Self::Focus,
        Self::Game,
        Self::Stream,
        Self::Chill,
        Self::Night,
        Self::Code,
        Self::Create,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Focus => "Focus",
            Self::Game => "Game",
            Self::Stream => "Stream",
            Self::Chill => "Chill",
            Self::Night => "Night",
            Self::Code => "Code",
            Self::Create => "Create",
        }
    }

    /// The number its key has: Alt and this.
    #[must_use]
    pub fn number(self) -> u8 {
        Self::ALL
            .iter()
            .position(|one| *one == self)
            .and_then(|at| u8::try_from(at + 1).ok())
            .unwrap_or_default()
    }

    /// The Scene Alt and `number` switch to: `Some(None)` is Alt+0, the
    /// Desktop. `None` for a number no Scene has.
    #[must_use]
    pub fn of_key(number: u8) -> Option<Option<Self>> {
        match usize::from(number).checked_sub(1) {
            None => Some(None),
            Some(at) => Self::ALL.get(at).copied().map(Some),
        }
    }

    /// The widgets it starts with, on the desktop and, if they have a tile,
    /// in the dock, as the site shows each Scene. The first is the last to
    /// drop off a tight dock.
    #[must_use]
    pub const fn starts_with(self) -> [WidgetKind; 2] {
        match self {
            Self::Focus => [WidgetKind::Focus, WidgetKind::NextEvent],
            Self::Game => [WidgetKind::GpuTemperature, WidgetKind::NowPlaying],
            Self::Stream | Self::Code => [WidgetKind::Cpu, WidgetKind::Clock],
            Self::Chill => [WidgetKind::NowPlaying, WidgetKind::Weather],
            Self::Night => [WidgetKind::Clock, WidgetKind::Weather],
            Self::Create => [WidgetKind::NowPlaying, WidgetKind::Focus],
        }
    }

    /// Whether it starts with Do Not Disturb on: Stream and Night hold the
    /// user's alerts, as the site says.
    #[must_use]
    pub const fn starts_quiet(self) -> bool {
        matches!(self, Self::Stream | Self::Night)
    }
}

/// What a Scene, or the Desktop, has on screen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SceneSet {
    /// The apps pinned to the dock, in order.
    pub pinned: Vec<PinnedApp>,
    /// The widgets on the desktop and in the dock.
    pub widgets: WidgetLayout,
}

/// One Scene's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scene {
    /// What it had when it was last left. `None` until then, and while it
    /// is on: what is on screen is its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<SceneSet>,
    /// "Do Not Disturb": Kaleo turns it on with the Scene.
    pub quiet: bool,
    /// When it turns on by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
}

impl Scene {
    #[must_use]
    pub const fn new(id: SceneId) -> Self {
        Self {
            set: None,
            quiet: id.starts_quiet(),
            when: None,
        }
    }
}

/// The Scenes section of the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenesSettings {
    /// The Scene that is on; `None` for the Desktop.
    pub on: Option<SceneId>,
    /// Alt+1 to Alt+7 and Alt+0 switch.
    pub keys: bool,
    /// Game turns on by itself with a full-screen game.
    #[serde(default = "yes")]
    pub games: bool,
    /// What is on turned on by itself, and this was on before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Back>,
    /// The user's own Desktop, put away while a Scene is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop: Option<SceneSet>,
    /// The Scenes changed from how they start.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scenes: BTreeMap<SceneId, Scene>,
}

const fn yes() -> bool {
    true
}

impl Default for ScenesSettings {
    fn default() -> Self {
        Self {
            on: None,
            keys: true,
            games: true,
            back: None,
            desktop: None,
            scenes: BTreeMap::new(),
        }
    }
}

impl ScenesSettings {
    #[must_use]
    pub fn scene(&self, id: SceneId) -> Scene {
        self.scenes
            .get(&id)
            .cloned()
            .unwrap_or_else(|| Scene::new(id))
    }

    pub fn scene_mut(&mut self, id: SceneId) -> &mut Scene {
        self.scenes.entry(id).or_insert_with(|| Scene::new(id))
    }

    /// Whether what is on wants Do Not Disturb.
    #[must_use]
    pub fn quiet(&self) -> bool {
        self.on.is_some_and(|id| self.scene(id).quiet)
    }

    /// The widgets put away with the Desktop and the other Scenes: not on
    /// screen now, but not removed either, so what they keep stays and
    /// their alarms ring.
    #[must_use]
    pub fn elsewhere(&self) -> Vec<PlacedWidget> {
        self.desktop
            .iter()
            .chain(self.scenes.values().filter_map(|scene| scene.set.as_ref()))
            .flat_map(|set| set.widgets.items.iter().copied())
            .collect()
    }

    fn put_away(&mut self, place: Option<SceneId>, set: SceneSet) {
        match place {
            Some(id) => self.scene_mut(id).set = Some(set),
            None => self.desktop = Some(set),
        }
    }

    fn take_out(&mut self, place: Option<SceneId>) -> Option<SceneSet> {
        match place {
            Some(id) => self.scenes.get_mut(&id)?.set.take(),
            None => self.desktop.take(),
        }
    }
}

impl Settings {
    /// Switches to `to`, or to the Desktop for `None`. `area` is the work
    /// area in DIP, for the widgets a Scene starts with. Returns whether
    /// anything changed.
    ///
    /// A Scene used for the first time starts with the Desktop's apps and
    /// its own two widgets.
    pub fn switch_scene(&mut self, to: Option<SceneId>, area: (i32, i32)) -> bool {
        let from = self.scenes.on;
        if from == to {
            return false;
        }
        let set = SceneSet {
            pinned: std::mem::take(&mut self.apps.pinned),
            widgets: std::mem::take(&mut self.widgets),
        };
        self.scenes.put_away(from, set);
        self.scenes.on = to;
        let next = self.scenes.take_out(to).unwrap_or_else(|| {
            let mut set = SceneSet {
                pinned: self
                    .scenes
                    .desktop
                    .as_ref()
                    .map(|desktop| desktop.pinned.clone())
                    .unwrap_or_default(),
                widgets: WidgetLayout::default(),
            };
            set.widgets.above = self.highest_widget();
            // No Desktop put away can only be a hand edit: an empty one.
            for kind in to.iter().flat_map(|id| id.starts_with()) {
                if kind.offered() {
                    let id = set.widgets.add(kind, WidgetSize::M, area).id();
                    set.widgets.pin(id);
                }
            }
            set
        });
        self.apps.pinned = next.pinned;
        self.widgets = next.widgets;
        // A new widget here never gets the number of one put away, or it
        // would take over what that one keeps.
        self.widgets.above = self.highest_widget();
        true
    }

    /// Saves the widgets of `place`, which may have been put away since
    /// they changed.
    pub fn save_widgets(&mut self, place: Option<SceneId>, layout: WidgetLayout) {
        if place == self.scenes.on {
            self.widgets = layout;
            return;
        }
        let set = match place {
            Some(id) => self.scenes.scenes.get_mut(&id).and_then(|s| s.set.as_mut()),
            None => self.scenes.desktop.as_mut(),
        };
        if let Some(set) = set {
            set.widgets = layout;
        }
    }

    /// The highest number any widget put away has.
    fn highest_widget(&self) -> u32 {
        self.scenes
            .elsewhere()
            .iter()
            .map(|item| item.id)
            .max()
            .unwrap_or_default()
    }
}

/// What to ask of Do Not Disturb now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietAsk {
    /// Turn it on, as Kaleo's own change.
    On,
    /// Take back what Kaleo turned on.
    Off,
}

/// Do Not Disturb as the Scenes want it, and whose it is. Kaleo only ever
/// takes back what it turned on itself: on already when the Scene came, or
/// switched by hand since, it is the user's and stays as it is.
#[allow(clippy::struct_excessive_bools, reason = "one question each")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SceneQuiet {
    /// The Scene that is on wants it.
    wanted: bool,
    /// Not done yet: Windows was still answering.
    due: bool,
    /// Just asked for, with no news of it yet: what is known is from
    /// before.
    asked: bool,
    /// Kaleo turned it on for a Scene and nobody has switched it since.
    ours: bool,
}

impl SceneQuiet {
    /// Another Scene is on, or this one's switch changed.
    pub fn want(&mut self, wanted: bool, on: bool, pending: bool) -> Option<QuietAsk> {
        if wanted == self.wanted && !self.due {
            return None;
        }
        self.wanted = wanted;
        self.due = true;
        self.settle(on, pending || self.asked)
    }

    /// The user switched it, or gave it an end of its own: whatever it is
    /// from here on, it is theirs.
    pub fn by_hand(&mut self) {
        self.ours = false;
        self.due = false;
        self.asked = false;
    }

    /// News of Do Not Disturb: `on` as Windows last confirmed it, or
    /// `pending` while it hasn't answered.
    pub fn heard(&mut self, on: bool, pending: bool) -> Option<QuietAsk> {
        self.asked = false;
        self.settle(on, pending)
    }

    fn settle(&mut self, on: bool, pending: bool) -> Option<QuietAsk> {
        if pending {
            return None;
        }
        if std::mem::take(&mut self.due) {
            if self.wanted {
                // On already: the user's, or still ours from the Scene
                // before.
                if on {
                    return None;
                }
                self.ours = true;
                self.asked = true;
                return Some(QuietAsk::On);
            }
            if std::mem::take(&mut self.ours) && on {
                self.asked = true;
                return Some(QuietAsk::Off);
            }
            return None;
        }
        // Off by hand, in Kaleo or in Windows: from here on it is theirs,
        // and it isn't turned on again behind their back.
        if !on {
            self.ours = false;
        }
        None
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;
    use crate::settings::{SETTINGS_VERSION, migrate};

    const AREA: (i32, i32) = (1920, 1040);

    fn desk() -> Settings {
        let mut settings = Settings::default();
        settings
            .widgets
            .add(WidgetKind::QuickNote, WidgetSize::L, AREA);
        settings.widgets.add(WidgetKind::Alarm, WidgetSize::S, AREA);
        settings
    }

    #[test]
    fn keys_and_scenes_go_both_ways() {
        assert_eq!(SceneId::of_key(0), Some(None));
        for id in SceneId::ALL {
            assert_eq!(SceneId::of_key(id.number()), Some(Some(id)));
        }
        assert_eq!(SceneId::Focus.number(), 1);
        assert_eq!(SceneId::Create.number(), 7);
        assert_eq!(SceneId::of_key(8), None);
    }

    #[test]
    fn alt_0_brings_the_desktop_back_as_it_was() {
        let mut settings = desk();
        let before = settings.clone();
        for id in SceneId::ALL {
            assert!(settings.switch_scene(Some(id), AREA));
            assert_ne!(settings.widgets.items, before.widgets.items);
        }
        assert!(settings.switch_scene(None, AREA));
        assert_eq!(settings.widgets.items, before.widgets.items);
        assert_eq!(settings.apps, before.apps);
        assert_eq!(settings.scenes.desktop, None);
        assert!(!settings.switch_scene(None, AREA), "on already");
    }

    #[test]
    fn a_scene_starts_with_its_widgets_out_and_in_the_dock() {
        for id in SceneId::ALL {
            let mut settings = desk();
            settings.switch_scene(Some(id), AREA);
            let offered: Vec<_> = id
                .starts_with()
                .into_iter()
                .filter(|kind| kind.offered())
                .collect();
            let out: Vec<_> = settings.widgets.items.iter().map(|w| w.kind).collect();
            assert_eq!(out, offered, "{id:?}");
            // Next event has no dock tile.
            let tiles = offered.iter().filter(|kind| kind.docks()).count();
            assert_eq!(settings.widgets.dock.len(), tiles, "{id:?}");
            assert!(id.starts_with()[0].docks(), "{id:?}");
        }
    }

    #[test]
    fn a_scene_keeps_what_was_changed_in_it() {
        let mut settings = desk();
        settings.switch_scene(Some(SceneId::Code), AREA);
        settings.widgets.add(WidgetKind::Uuid, WidgetSize::S, AREA);
        let code = settings.widgets.clone();
        settings.switch_scene(Some(SceneId::Chill), AREA);
        settings.switch_scene(Some(SceneId::Code), AREA);
        assert_eq!(settings.widgets.items, code.items);
        assert_eq!(settings.widgets.dock, code.dock);
    }

    #[test]
    fn no_two_widgets_share_a_number_whatever_scene_they_are_in() {
        let mut settings = desk();
        for id in [Some(SceneId::Focus), Some(SceneId::Night), None] {
            settings.switch_scene(id, AREA);
            settings.widgets.add(WidgetKind::Alarm, WidgetSize::S, AREA);
        }
        settings.switch_scene(Some(SceneId::Focus), AREA);
        settings.widgets.add(WidgetKind::Todos, WidgetSize::S, AREA);
        let mut ids: Vec<u32> = settings
            .scenes
            .elsewhere()
            .iter()
            .chain(&settings.widgets.items)
            .map(|item| item.id)
            .collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all);
    }

    #[test]
    fn widgets_moved_as_the_scene_changed_are_saved_where_they_belong() {
        let mut settings = desk();
        let mut moved = settings.widgets.clone();
        moved.items.pop();
        settings.switch_scene(Some(SceneId::Focus), AREA);
        let focus = settings.widgets.clone();
        settings.save_widgets(None, moved.clone());
        assert_eq!(settings.widgets, focus);
        settings.switch_scene(None, AREA);
        assert_eq!(settings.widgets.items, moved.items);
    }

    #[test]
    fn what_is_put_away_is_not_gone() {
        let mut settings = desk();
        assert!(settings.scenes.elsewhere().is_empty());
        settings.switch_scene(Some(SceneId::Focus), AREA);
        let kinds: Vec<_> = settings
            .scenes
            .elsewhere()
            .iter()
            .map(|item| item.kind)
            .collect();
        assert_eq!(kinds, [WidgetKind::QuickNote, WidgetKind::Alarm]);
    }

    #[test]
    fn the_file_keeps_it_all() {
        let mut settings = desk();
        settings.switch_scene(Some(SceneId::Night), AREA);
        settings.scenes.scene_mut(SceneId::Game).quiet = true;
        let doc = serde_json::to_value(&settings).unwrap();
        assert_eq!(doc["scenes"]["on"], "night");
        let (read, from) = migrate(doc).unwrap();
        assert_eq!((read, from), (settings, SETTINGS_VERSION));
    }

    #[test]
    fn quiet_is_taken_back_only_when_it_was_kaleo_s() {
        // Off, a Scene turns it on, and leaving it takes it back.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(true, false, false), Some(QuietAsk::On));
        assert_eq!(quiet.heard(false, true), None);
        assert_eq!(quiet.heard(true, false), None);
        assert_eq!(quiet.want(false, true, false), Some(QuietAsk::Off));

        // On by hand before the Scene: it stays on after it.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(true, true, false), None);
        assert_eq!(quiet.want(false, true, false), None);
    }

    #[test]
    fn switched_by_hand_during_a_scene_it_is_the_user_s() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(true, false, false), Some(QuietAsk::On));
        assert_eq!(quiet.heard(true, false), None);
        // Off by hand: not turned on again. On by hand later: it stays.
        assert_eq!(quiet.heard(false, false), None);
        assert_eq!(quiet.heard(true, false), None);
        assert_eq!(quiet.want(false, true, false), None);
    }

    #[test]
    fn from_one_quiet_scene_to_another_it_stays_on_and_stays_kaleo_s() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(true, false, false), Some(QuietAsk::On));
        assert_eq!(quiet.heard(true, false), None);
        assert_eq!(quiet.want(true, true, false), None);
        assert_eq!(quiet.want(false, true, false), Some(QuietAsk::Off));
    }

    #[test]
    fn left_again_at_once_it_still_goes_off() {
        // Alt+5 and Alt+0 before there is any news of the first.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(true, false, false), Some(QuietAsk::On));
        assert_eq!(quiet.want(false, false, false), None);
        assert_eq!(quiet.heard(false, true), None);
        assert_eq!(quiet.heard(true, false), Some(QuietAsk::Off));
    }

    #[test]
    fn an_end_the_user_gave_it_outlives_the_scene() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(true, false, false), Some(QuietAsk::On));
        assert_eq!(quiet.heard(true, false), None);
        quiet.by_hand();
        assert_eq!(quiet.want(false, true, false), None);
    }

    #[test]
    fn it_waits_for_windows_to_answer() {
        // At start-up, a Scene still on from last time.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(true, false, true), None);
        assert_eq!(quiet.heard(false, false), Some(QuietAsk::On));
        // Left again before Windows confirmed the switch.
        assert_eq!(quiet.want(false, false, true), None);
        assert_eq!(quiet.heard(true, false), Some(QuietAsk::Off));
    }
}
