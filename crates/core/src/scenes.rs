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
//! The pins and the widgets on screen are changed on other threads than the
//! file is written, so a change may be saved after the Scene it was made in
//! was left. Each therefore says which one it is of ([`Changes`],
//! [`Settings::save_pins`], [`Settings::save_widgets`]).
//!
//! Wallpaper, glass style and the light or dark setting join a [`Scene`]
//! with the parts of the app that apply them.

pub mod auto;
pub mod begin;
pub mod open;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::apps::PinnedApp;
use crate::settings::Settings;
use crate::widgets::{PlacedWidget, WidgetKind, WidgetLayout, WidgetSize};
use auto::{Back, Cause, Kind, When};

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

/// The mode with no Scene on.
pub const DESKTOP_MODE: &str = "desktop";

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

    /// Its mode in Figma, `data-scene` on a page and in the glass's list of
    /// texts. The Desktop's is [`DESKTOP_MODE`].
    #[must_use]
    pub const fn mode(self) -> &'static str {
        match self {
            Self::Focus => "focus",
            Self::Game => "game",
            Self::Stream => "stream",
            Self::Chill => "chill",
            Self::Night => "night",
            Self::Code => "code",
            Self::Create => "create",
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

    /// The timer it starts as it comes on, in minutes: Focus and Create run
    /// one, as the site says.
    #[must_use]
    pub const fn starts_timer(self) -> Option<u32> {
        match self {
            Self::Focus | Self::Create => Some(25),
            Self::Game | Self::Stream | Self::Chill | Self::Night | Self::Code => None,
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
    /// It turned on for the first time and the Start menu's apps aren't
    /// known yet: the Desktop's apps, which it has until they are. With
    /// other apps in its dock by then, the user has changed them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given: Option<Vec<PinnedApp>>,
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
            given: None,
            quiet: id.starts_quiet(),
            when: None,
        }
    }
}

/// The Scenes section of the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools, reason = "each a setting of its own")]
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
    /// What would turn a Scene on now, had the user not switched since it
    /// began: also after a restart it waits until it has ended and begun
    /// again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turned_down: Vec<Cause>,
    /// Every reason for a Scene to be on that holds, in the order they
    /// began: of two alike the last wins, also after a restart, when both
    /// are there already.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub began: Vec<Cause>,
    /// The user's own Desktop, put away while a Scene is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop: Option<SceneSet>,
    /// The user switched Do Not Disturb off by hand in the Scene that is
    /// on: it stays off until they leave it, also after a restart. Left out
    /// of the file while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet_off: bool,
    /// The first Scene by its key has come, and with it the toast that says
    /// how to go back. Left out of the file while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub key_hint: bool,
    /// The user was told why Game turned on by itself with a game, and how
    /// to go back: once per PC. Left out of the file while false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub game_hint: bool,
    /// The same for a Scene with a time or an app the user set.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub self_hint: bool,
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
            turned_down: Vec::new(),
            began: Vec::new(),
            desktop: None,
            quiet_off: false,
            key_hint: false,
            game_hint: false,
            self_hint: false,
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

    /// The user switched with a key. The first one that turns a Scene on
    /// brings a toast with the way back, once per PC. `goes_back` is
    /// whether Alt+0 is Kaleo's: with another app's, the toast would be
    /// wrong, and waits for a time when it isn't.
    pub fn came_by_key(&mut self, goes_back: bool) {
        self.key_hint |= self.on.is_some() && goes_back;
    }

    /// Whether the user was told why a Scene turned on by itself for a
    /// reason like `why` (KD-292).
    pub const fn self_told(&mut self, why: Kind) -> &mut bool {
        match why {
            Kind::Game => &mut self.game_hint,
            Kind::App | Kind::Time => &mut self.self_hint,
        }
    }

    /// The pins of every place: `on_screen` of the one that is on, and those
    /// put away.
    #[must_use]
    pub fn places<'a>(&'a self, on_screen: &'a [PinnedApp]) -> Vec<&'a [PinnedApp]> {
        let away = self.sets().map(|(_, set)| set.pinned.as_slice());
        [on_screen].into_iter().chain(away).collect()
    }

    /// Whether what is on wants Do Not Disturb.
    #[must_use]
    pub fn quiet(&self) -> bool {
        !self.quiet_off && self.on.is_some_and(|id| self.scene(id).quiet)
    }

    /// What is put away, with what it is of: the Desktop and the Scenes
    /// that aren't on.
    fn sets(&self) -> impl Iterator<Item = (Option<SceneId>, &SceneSet)> {
        let desktop = self.desktop.iter().map(|set| (None, set));
        let scenes = self.scenes.iter();
        desktop.chain(scenes.filter_map(|(id, scene)| Some((Some(*id), scene.set.as_ref()?))))
    }

    /// The widgets put away with the Desktop and the other Scenes: not on
    /// screen now, but not removed either, so what they keep stays and
    /// their alarms ring.
    #[must_use]
    pub fn elsewhere(&self) -> Vec<PlacedWidget> {
        let items = self.sets().flat_map(|(_, set)| &set.widgets.items);
        items.copied().collect()
    }

    /// As [`Self::elsewhere`], with the Scene each layout is of.
    #[must_use]
    pub fn put_away_widgets(&self) -> Vec<(Option<SceneId>, WidgetLayout)> {
        self.sets()
            .map(|(place, set)| (place, set.widgets.clone()))
            .collect()
    }

    /// Whether `place` has nothing put away, so it starts with new widgets.
    #[must_use]
    pub fn first_time(&self, place: Option<SceneId>) -> bool {
        !self.sets().any(|(of, _)| of == place)
    }

    fn set_mut(&mut self, place: Option<SceneId>) -> Option<&mut SceneSet> {
        match place {
            Some(id) => self.scenes.get_mut(&id)?.set.as_mut(),
            None => self.desktop.as_mut(),
        }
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
    /// area in DIP, for the widgets a Scene starts with, whose numbers are
    /// above `above`: one added on screen meanwhile may not be saved yet.
    /// Returns whether anything changed.
    ///
    /// A Scene used for the first time starts with the Desktop's apps, until
    /// [`Self::start_pins`] gives it its own, and with its own widgets.
    pub fn switch_scene(&mut self, to: Option<SceneId>, area: (i32, i32), above: u32) -> bool {
        let from = self.scenes.on;
        if from == to {
            return false;
        }
        let above = above.max(self.highest_widget());
        self.scenes.quiet_off = false;
        let set = SceneSet {
            pinned: std::mem::take(&mut self.apps.pinned),
            widgets: std::mem::take(&mut self.widgets),
        };
        self.scenes.put_away(from, set);
        self.scenes.on = to;
        let new = to.filter(|_| self.scenes.first_time(to));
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
            set.widgets.above = above;
            // No Desktop put away can only be a hand edit: an empty one.
            for kind in to.iter().flat_map(|id| id.starts_with()) {
                if kind.offered() {
                    let id = set.widgets.add(kind, WidgetSize::M, area).id();
                    set.widgets.pin(id);
                }
            }
            for &kind in to.iter().flat_map(|id| id.starts_on_desk()) {
                if kind.offered() {
                    set.widgets.add(kind, WidgetSize::S, area);
                }
            }
            set
        });
        self.apps.pinned = next.pinned;
        if let Some(id) = new {
            self.scenes.scene_mut(id).given = Some(self.apps.pinned.clone());
        }
        self.widgets = next.widgets;
        // A new widget here never gets the number of one put away, or it
        // would take over what that one keeps.
        self.widgets.above = above;
        true
    }

    /// The timer of the Scene that is on: its minutes, and the number of
    /// its Focus widget, if the user kept one.
    #[must_use]
    pub fn scene_timer(&self) -> Option<(u32, Option<u32>)> {
        let minutes = self.scenes.on?.starts_timer()?;
        let mut widgets = self.widgets.items.iter();
        let focus = widgets.find(|widget| widget.kind == WidgetKind::Focus);
        Some((minutes, focus.map(|widget| widget.id)))
    }

    /// Saves the pinned apps of `place`, which may have been put away since
    /// they changed.
    pub fn save_pins(&mut self, place: Option<SceneId>, pins: Vec<PinnedApp>) {
        let before = if place == self.scenes.on {
            std::mem::replace(&mut self.apps.pinned, pins)
        } else if let Some(set) = self.scenes.set_mut(place) {
            std::mem::replace(&mut set.pinned, pins)
        } else {
            return;
        };
        // The last pin of an app may go: a Scene that turns on with it keeps
        // what the pin knew.
        for when in self.scenes.scenes.values_mut().map(|scene| &mut scene.when) {
            if let Some(When::App { key, pin, .. }) = when
                && let Some(known) = before.iter().find(|one| one.identity.key() == *key)
            {
                *pin = Some(known.identity.clone());
            }
        }
    }

    /// Saves the widgets of `place`, which may have been put away since
    /// they changed.
    pub fn save_widgets(&mut self, place: Option<SceneId>, layout: WidgetLayout) {
        if place == self.scenes.on {
            self.widgets = layout;
        } else if let Some(set) = self.scenes.set_mut(place) {
            set.widgets = layout;
        }
    }

    /// The highest number any widget has or had, put away or not.
    #[must_use]
    pub fn highest_widget(&self) -> u32 {
        let away = self.scenes.sets().map(|(_, set)| &set.widgets);
        away.chain([&self.widgets])
            .flat_map(|layout| {
                let items = layout.items.iter().map(|item| item.id);
                items.chain([layout.above])
            })
            .chain(self.taken_out.iter().map(|one| one.id))
            .max()
            .unwrap_or_default()
    }
}

/// What was changed on screen (the pins, the widgets) and which Scene it is
/// of, until the file has it. The file is written on another thread, so a
/// Scene may be shown again as the file had it before the last change made
/// in it was saved: then that change is the newer one and stays.
#[derive(Debug, Clone)]
pub struct Changes<T> {
    made: u64,
    unsaved: BTreeMap<Option<SceneId>, (u64, T)>,
}

impl<T> Default for Changes<T> {
    fn default() -> Self {
        Self {
            made: 0,
            unsaved: BTreeMap::new(),
        }
    }
}

impl<T: Clone> Changes<T> {
    /// `now` is what `place` has from here on. Returns the change's number,
    /// for its save to say when it is in the file.
    pub fn made(&mut self, place: Option<SceneId>, now: &T) -> u64 {
        self.made += 1;
        self.unsaved.insert(place, (self.made, now.clone()));
        self.made
    }

    /// What `place` has, when the file with every change up to `saved` in
    /// it says `file`.
    pub fn newest(&mut self, place: Option<SceneId>, saved: u64, file: T) -> T {
        self.unsaved.retain(|_, (number, _)| *number > saved);
        self.unsaved
            .get(&place)
            .map_or(file, |(_, change)| change.clone())
    }
}

/// The pinned apps the dock shows, and which Scene they are of.
#[derive(Debug, Clone, Default)]
pub struct Pins {
    pub list: Vec<PinnedApp>,
    place: Option<SceneId>,
    changes: Changes<Vec<PinnedApp>>,
    /// What the places put away had. A menu closes as the Scene it was
    /// opened in goes, and its choice can come a moment later.
    away: BTreeMap<Option<SceneId>, Vec<PinnedApp>>,
}

/// Pinned apps to save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavePins {
    /// Of the Desktop for `None`.
    pub place: Option<SceneId>,
    pub pins: Vec<PinnedApp>,
    /// The change's number ([`Changes`]).
    pub number: u64,
}

/// Pinned apps to show, as the file has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowPins {
    pub place: Option<SceneId>,
    pub pins: Vec<PinnedApp>,
    /// The number of the last change in the file.
    pub saved: u64,
}

impl Pins {
    #[must_use]
    pub fn new(place: Option<SceneId>, list: Vec<PinnedApp>) -> Self {
        Self {
            list,
            place,
            changes: Changes::default(),
            away: BTreeMap::new(),
        }
    }

    /// The place `list` is of.
    #[must_use]
    pub fn place(&self) -> Option<SceneId> {
        self.place
    }

    /// Changes the pins of `place`, also when another one is shown by now.
    /// `change` says whether it did anything. Returns what to save.
    pub fn change_in(
        &mut self,
        place: Option<SceneId>,
        change: impl FnOnce(&mut Vec<PinnedApp>) -> bool,
    ) -> Option<SavePins> {
        let list = if place == self.place {
            &mut self.list
        } else {
            self.away.get_mut(&place)?
        };
        change(list).then(|| SavePins {
            place,
            number: self.changes.made(place, list),
            pins: list.clone(),
        })
    }

    /// `list` was changed: what to save.
    pub fn changed(&mut self) -> SavePins {
        SavePins {
            place: self.place,
            pins: self.list.clone(),
            number: self.changes.made(self.place, &self.list),
        }
    }

    /// Another Scene is on. Returns whether its list is another one.
    pub fn show(&mut self, ShowPins { place, pins, saved }: ShowPins) -> bool {
        let pins = self.changes.newest(place, saved, pins);
        let other = pins != self.list;
        let before = std::mem::replace(&mut self.list, pins);
        self.away.insert(self.place, before);
        self.away.remove(&place);
        self.place = place;
        other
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

/// What is known of Do Not Disturb now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuietNews {
    /// As Windows last confirmed it, or as Kaleo's own quiet is.
    pub on: bool,
    /// Windows hasn't answered yet.
    pub pending: bool,
    /// `on` is Windows' own. `false`: Windows has never answered, so it is
    /// Kaleo's own quiet, which says nothing about Windows.
    pub windows: bool,
}

/// What follows from news of Do Not Disturb.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Heard {
    pub ask: Option<QuietAsk>,
    /// The user switched it off in a Scene that wants it on: it stays off
    /// until they leave that Scene ([`ScenesSettings::quiet_off`]).
    pub left_off: bool,
}

/// Do Not Disturb as the Scenes want it, and whose it is. Kaleo only ever
/// takes back what it turned on itself: on already when the Scene came, or
/// switched by hand since, it is the user's and stays as it is.
#[allow(clippy::struct_excessive_bools, reason = "one question each")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SceneQuiet {
    /// The Scene that is on.
    place: Option<SceneId>,
    /// It wants Do Not Disturb.
    wanted: bool,
    /// Not done yet: Windows was still answering.
    due: bool,
    /// Just asked for, with no news of it yet: what is known is from
    /// before.
    asked: bool,
    /// Kaleo turned it on for a Scene and nobody has switched it since.
    ours: bool,
    /// The user switched it off in the Scene that is on.
    left_off: bool,
    /// Windows' last answer; `None` before its first.
    windows: Option<bool>,
}

impl SceneQuiet {
    /// Another Scene is on (`place`), or this one's switch changed.
    pub fn want(
        &mut self,
        place: Option<SceneId>,
        wanted: bool,
        news: QuietNews,
    ) -> Option<QuietAsk> {
        if news.windows && !news.pending {
            self.windows = Some(news.on);
        }
        // Left off in the Scene before says nothing about this one.
        let anew = self.left_off && place != self.place;
        self.place = place;
        if wanted == self.wanted && !self.due && !anew {
            return None;
        }
        self.wanted = wanted;
        self.left_off = false;
        self.due = true;
        self.settle(news.on, news.pending || self.asked)
    }

    /// The user switched it to `on` in Kaleo, or gave it an end of its own:
    /// whatever it is from here on, it is theirs. Returns whether they left
    /// it off in a Scene that wants it on; of Windows' own that is only
    /// known once Windows says so ([`Self::heard`]).
    pub fn by_hand(&mut self, on: bool, news: QuietNews) -> bool {
        // A switch while Windows hasn't answered is dropped (`quiet.rs`).
        if news.pending {
            return false;
        }
        self.ours = false;
        self.due = false;
        self.asked = false;
        let left_off = self.wanted && !on && !news.windows;
        self.left_off |= left_off;
        left_off
    }

    /// News of Do Not Disturb. Only a change after Windows' first good
    /// answer is the user's: that one says how Windows was when Kaleo
    /// asked, and may come minutes after the start.
    pub fn heard(&mut self, news: QuietNews) -> Heard {
        self.asked = false;
        let mut left_off = false;
        if news.windows && !news.pending {
            match self.windows.replace(news.on) {
                None => {
                    // Until now it was Kaleo's own quiet.
                    self.ours = false;
                    self.due |= self.wanted && !self.left_off;
                }
                Some(before) => left_off = before && !news.on && self.wanted && !self.due,
            }
            self.left_off |= left_off;
        }
        Heard {
            ask: self.settle(news.on, news.pending),
            left_off,
        }
    }

    /// Windows is there now and has it `windows_on`; until now it was
    /// Kaleo's own quiet. One the Scene turned on meanwhile is on its way to
    /// Windows and stays the Scene's (KD-200), unless Windows had it on
    /// already: then it is the user's.
    pub fn reached(&mut self, windows_on: bool) {
        if self.windows.replace(windows_on).is_some() {
            return;
        }
        if windows_on || !self.ours {
            self.ours = false;
            self.due |= self.wanted && !self.left_off;
        }
    }

    /// A Smart moment that turned it on is over. If the Scene that is on
    /// wants it on, it stays, and from here on it is the Scene's. Returns
    /// whether it does.
    pub fn take_over(&mut self) -> bool {
        let keeps = self.wanted && !self.left_off;
        self.ours |= keeps;
        keeps
    }

    /// What was asked for last isn't done: a Smart moment keeps Do Not
    /// Disturb on and has taken it over.
    pub fn kept_by_moment(&mut self) {
        self.asked = false;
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
    const NIGHT: Option<SceneId> = Some(SceneId::Night);

    fn add(name: &str) -> impl FnOnce(&mut Vec<PinnedApp>) -> bool {
        let app = pin(name);
        move |pins| {
            pins.push(app);
            true
        }
    }

    #[test]
    fn a_pin_chosen_as_the_scene_changes_is_of_the_scene_its_menu_was_in() {
        let mut pins = Pins::new(None, vec![pin("mine")]);
        let show = |place, names: &[&str], saved| ShowPins {
            place,
            pins: names.iter().map(|name| pin(name)).collect(),
            saved,
        };
        pins.show(show(NIGHT, &["dark"], 0));
        // Chosen in the Desktop's menu; it comes when Night is on.
        let save = pins.change_in(None, add("late")).unwrap();
        assert_eq!((save.place, save.number), (None, 1));
        assert_eq!(save.pins, [pin("mine"), pin("late")]);
        assert_eq!(pins.list, [pin("dark")], "Night keeps its own");
        // Back before that is saved: the file is behind.
        assert!(pins.show(show(None, &["mine"], 0)));
        assert_eq!(pins.list, [pin("mine"), pin("late")]);
        // And taken off again in the Scene that is on.
        let off = pins.change_in(None, |list| list.pop().is_some()).unwrap();
        assert_eq!((off.place, off.pins), (None, vec![pin("mine")]));
        assert_eq!(pins.list, [pin("mine")]);
        // Nothing changed, nothing to save; nor for one never shown.
        assert_eq!(pins.change_in(NIGHT, |_| false), None);
        assert_eq!(pins.change_in(Some(SceneId::Game), add("x")), None);
    }

    /// Do Not Disturb as Windows says it is.
    const fn windows(on: bool) -> QuietNews {
        QuietNews {
            on,
            pending: false,
            windows: true,
        }
    }
    const ON: QuietNews = windows(true);
    const OFF: QuietNews = windows(false);
    /// Windows was asked and hasn't answered.
    const WAITING: QuietNews = QuietNews {
        pending: true,
        ..OFF
    };
    /// The start: Windows was never heard.
    const STARTING: QuietNews = QuietNews {
        windows: false,
        ..WAITING
    };
    /// Windows gave no answer: Kaleo's own quiet for now.
    const fn own(on: bool) -> QuietNews {
        QuietNews {
            on,
            pending: false,
            windows: false,
        }
    }

    fn pin(name: &str) -> PinnedApp {
        serde_json::from_value(serde_json::json!({
            "name": name,
            "identity": { "exe": format!("C:\\{name}.exe") },
            "launch": { "kind": "exe", "path": format!("C:\\{name}.exe") },
        }))
        .unwrap()
    }

    fn names(pins: &[PinnedApp]) -> Vec<&str> {
        pins.iter().map(|pin| pin.name.as_str()).collect()
    }

    fn desk() -> Settings {
        let mut settings = Settings::default();
        settings
            .widgets
            .add(WidgetKind::QuickNote, WidgetSize::L, AREA);
        settings.widgets.add(WidgetKind::Alarm, WidgetSize::S, AREA);
        settings
    }

    #[test]
    fn focus_and_create_start_the_timer_of_their_own_widget() {
        let mut settings = Settings::default();
        assert_eq!(settings.scene_timer(), None, "the Desktop");
        for scene in SceneId::ALL {
            settings.switch_scene(Some(scene), AREA, 0);
            let runs = matches!(scene, SceneId::Focus | SceneId::Create);
            assert_eq!(settings.scene_timer().is_some(), runs, "{scene:?}");
            if let Some((minutes, focus)) = settings.scene_timer() {
                assert_eq!(minutes, 25);
                let widget = settings
                    .widgets
                    .items
                    .iter()
                    .find(|widget| Some(widget.id) == focus);
                assert_eq!(widget.map(|widget| widget.kind), Some(WidgetKind::Focus));
            }
        }
        // Taken off by the user: the Island's own timer.
        settings
            .widgets
            .items
            .retain(|widget| widget.kind != WidgetKind::Focus);
        assert_eq!(settings.scene_timer(), Some((25, None)));
    }

    /// KD-292: a time the user set themselves says nothing about games.
    #[test]
    fn why_a_scene_came_is_told_once_for_a_game_and_once_for_what_the_user_set() {
        let mut scenes = ScenesSettings::default();
        let old = serde_json::to_string(&scenes).unwrap_or_default();
        assert!(!old.contains("Hint"), "{old}");
        *scenes.self_told(Kind::Time) = true;
        assert!(*scenes.self_told(Kind::App));
        assert!(!*scenes.self_told(Kind::Game));
        *scenes.self_told(Kind::Game) = true;
        let file = serde_json::to_string(&scenes).unwrap_or_default();
        assert!(
            file.contains("\"gameHint\":true") && file.contains("\"selfHint\":true"),
            "{file}"
        );
        assert_eq!(
            serde_json::from_str::<ScenesSettings>(&file).ok(),
            Some(scenes)
        );
    }

    #[test]
    fn the_way_back_is_told_at_the_first_scene_by_key() {
        let mut scenes = ScenesSettings::default();
        // Alt+0 on the Desktop, and a Scene while another app has Alt+0.
        scenes.came_by_key(true);
        assert!(!scenes.key_hint);
        scenes.on = Some(SceneId::Focus);
        scenes.came_by_key(false);
        assert!(!scenes.key_hint);
        scenes.came_by_key(true);
        assert!(scenes.key_hint);
        // For good: also after Alt+0, and after a restart.
        scenes.on = None;
        scenes.came_by_key(true);
        let file = serde_json::to_string(&scenes).unwrap_or_default();
        assert!(file.contains("\"keyHint\":true"), "{file}");
        assert_eq!(
            serde_json::from_str::<ScenesSettings>(&file).ok(),
            Some(scenes)
        );
        // A file from before it has none.
        let old = serde_json::to_string(&ScenesSettings::default()).unwrap_or_default();
        assert!(!old.contains("keyHint"), "{old}");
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
            assert!(settings.switch_scene(Some(id), AREA, 0));
            assert_ne!(settings.widgets.items, before.widgets.items);
        }
        assert!(settings.switch_scene(None, AREA, 0));
        assert_eq!(settings.widgets.items, before.widgets.items);
        assert_eq!(settings.apps, before.apps);
        assert_eq!(settings.scenes.desktop, None);
        assert!(!settings.switch_scene(None, AREA, 0), "on already");
    }

    #[test]
    fn a_scene_starts_with_its_widgets_out_and_in_the_dock() {
        for id in SceneId::ALL {
            let mut settings = desk();
            settings.switch_scene(Some(id), AREA, 0);
            let offered: Vec<_> = id
                .starts_with()
                .into_iter()
                .filter(|kind| kind.offered())
                .collect();
            let out: Vec<_> = settings.widgets.items.iter().map(|w| w.kind).collect();
            assert_eq!(out, id.comes_with(), "{id:?}");
            assert!(out.len() <= id.starts_with_many() as usize, "{id:?}");
            assert!(settings.widgets.waiting.is_empty(), "{id:?}");
            // Next event has no dock tile.
            let tiles = offered.iter().filter(|kind| kind.docks()).count();
            assert_eq!(settings.widgets.dock.len(), tiles, "{id:?}");
            assert!(id.starts_with()[0].docks(), "{id:?}");
        }
    }

    #[test]
    fn a_scene_keeps_what_was_changed_in_it() {
        let mut settings = desk();
        settings.switch_scene(Some(SceneId::Code), AREA, 0);
        settings.widgets.add(WidgetKind::Uuid, WidgetSize::S, AREA);
        let code = settings.widgets.clone();
        settings.switch_scene(Some(SceneId::Chill), AREA, 0);
        settings.switch_scene(Some(SceneId::Code), AREA, 0);
        assert_eq!(settings.widgets.items, code.items);
        assert_eq!(settings.widgets.dock, code.dock);
    }

    #[test]
    fn no_two_widgets_share_a_number_whatever_scene_they_are_in() {
        let mut settings = desk();
        for id in [Some(SceneId::Focus), Some(SceneId::Night), None] {
            settings.switch_scene(id, AREA, 0);
            settings.widgets.add(WidgetKind::Alarm, WidgetSize::S, AREA);
        }
        settings.switch_scene(Some(SceneId::Focus), AREA, 0);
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
        settings.switch_scene(Some(SceneId::Focus), AREA, 0);
        let focus = settings.widgets.clone();
        settings.save_widgets(None, moved.clone());
        assert_eq!(settings.widgets, focus);
        settings.switch_scene(None, AREA, 0);
        assert_eq!(settings.widgets.items, moved.items);
    }

    #[test]
    fn a_pin_made_as_the_scene_changed_is_saved_where_it_belongs() {
        let mut settings = desk();
        settings.apps.pinned = vec![pin("a")];
        settings.switch_scene(NIGHT, AREA, 0);
        settings.save_pins(NIGHT, vec![pin("night")]);
        settings.switch_scene(None, AREA, 0);

        // The dock still shows the Desktop's when the switch is saved.
        let mut dock = Pins::new(None, settings.apps.pinned.clone());
        settings.switch_scene(NIGHT, AREA, 0);
        dock.list.push(pin("b"));
        let save = dock.changed();
        assert_eq!((save.place, save.number), (None, 1));
        settings.save_pins(save.place, save.pins);
        assert_eq!(names(&settings.apps.pinned), ["night"]);
        assert!(dock.show(ShowPins {
            place: NIGHT,
            pins: settings.apps.pinned.clone(),
            saved: 0,
        }));
        assert_eq!(names(&dock.list), ["night"]);
        settings.switch_scene(None, AREA, 0);
        assert_eq!(names(&settings.apps.pinned), ["a", "b"]);
    }

    #[test]
    fn a_change_the_file_does_not_have_yet_stays_on_screen() {
        let mut dock = Pins::new(None, vec![pin("a")]);
        dock.list.push(pin("b"));
        let save = dock.changed();
        // There and back before the save: the file still has the old list.
        let show = |place, saved| ShowPins {
            place,
            pins: vec![pin("a")],
            saved,
        };
        assert!(dock.show(show(NIGHT, 0)));
        assert!(dock.show(show(None, 0)));
        assert_eq!(names(&dock.list), ["a", "b"]);
        // Once saved, the file is right, whatever it says.
        assert!(dock.show(show(None, save.number)));
        assert_eq!(names(&dock.list), ["a"]);
    }

    #[test]
    fn a_widget_added_during_a_switch_shares_no_number() {
        let mut settings = desk();
        // Added on screen, not saved yet: number 3.
        let mut screen = settings.widgets.clone();
        let added = screen.add(WidgetKind::Todos, WidgetSize::S, AREA).id();
        assert!(settings.scenes.first_time(NIGHT));
        settings.switch_scene(NIGHT, AREA, added);
        assert!(!settings.scenes.first_time(None));
        settings.save_widgets(None, screen);
        let away = settings.scenes.elsewhere();
        assert!(away.iter().any(|item| item.id == added));
        for item in &settings.widgets.items {
            assert!(away.iter().all(|other| other.id != item.id));
        }
        assert_eq!(settings.highest_widget(), 5);
    }

    #[test]
    fn what_is_put_away_is_not_gone() {
        let mut settings = desk();
        assert!(settings.scenes.elsewhere().is_empty());
        settings.switch_scene(Some(SceneId::Focus), AREA, 0);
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
        settings.switch_scene(Some(SceneId::Night), AREA, 0);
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
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(WAITING).ask, None);
        assert_eq!(quiet.heard(ON).ask, None);
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));

        // On by hand before the Scene: it stays on after it.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, ON), None);
        assert_eq!(quiet.want(None, false, ON), None);
    }

    #[test]
    fn switched_by_hand_during_a_scene_it_is_the_user_s() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(ON).ask, None);
        // Off by hand: not turned on again. On by hand later: it stays.
        assert_eq!(quiet.heard(OFF).ask, None);
        assert_eq!(quiet.heard(ON).ask, None);
        assert_eq!(quiet.want(None, false, ON), None);
    }

    #[test]
    fn from_one_quiet_scene_to_another_it_stays_on_and_stays_kaleo_s() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(ON).ask, None);
        assert_eq!(quiet.want(Some(SceneId::Stream), true, ON), None);
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));
    }

    /// Quiet hours turned it on and end while Night is on.
    #[test]
    fn a_moment_s_quiet_becomes_the_scene_s_when_the_moment_ends() {
        let mut quiet = SceneQuiet::default();
        assert!(!quiet.take_over(), "the Desktop doesn't want it");
        assert_eq!(quiet.want(NIGHT, true, ON), None);
        assert!(quiet.take_over());
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));
        // Off by hand in Night, it isn't kept on.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, ON), None);
        assert!(quiet.heard(OFF).left_off);
        assert!(!quiet.take_over());
    }

    /// Night is left inside quiet hours: they keep it, and it is off by
    /// hand only when the user switches it.
    #[test]
    fn quiet_a_moment_keeps_is_no_longer_the_scene_s() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(ON).ask, None);
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));
        quiet.kept_by_moment();
        // Another quiet Scene, and out of it: still the moment's.
        assert_eq!(quiet.want(NIGHT, true, ON), None);
        assert_eq!(quiet.want(None, false, ON), None);
    }

    #[test]
    fn left_again_at_once_it_still_goes_off() {
        // Alt+5 and Alt+0 before there is any news of the first.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.want(None, false, OFF), None);
        assert_eq!(quiet.heard(WAITING).ask, None);
        assert_eq!(quiet.heard(ON).ask, Some(QuietAsk::Off));
    }

    #[test]
    fn an_end_the_user_gave_it_outlives_the_scene() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(ON).ask, None);
        assert!(!quiet.by_hand(true, ON));
        assert_eq!(quiet.want(None, false, ON), None);
    }

    #[test]
    fn it_waits_for_windows_to_answer() {
        // At start-up, a Scene still on from last time.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, STARTING), None);
        assert_eq!(quiet.heard(OFF).ask, Some(QuietAsk::On));
        // Left again before Windows confirmed the switch.
        assert_eq!(quiet.want(None, false, WAITING), None);
        assert_eq!(quiet.heard(ON).ask, Some(QuietAsk::Off));
    }

    #[test]
    fn a_late_first_answer_is_not_the_user_s() {
        // At start Windows gives no answer, so it is Kaleo's own quiet.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, STARTING), None);
        assert_eq!(quiet.heard(own(false)).ask, Some(QuietAsk::On));
        assert_eq!(quiet.heard(own(true)), Heard::default());
        // Then it answers: off, as it always was.
        let first = Heard {
            ask: Some(QuietAsk::On),
            left_off: false,
        };
        assert_eq!(quiet.heard(OFF), first);
        assert_eq!(quiet.heard(WAITING), Heard::default());
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));

        // On already when it answers: the user's, so it stays after Night.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, own(false)), Some(QuietAsk::On));
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.want(None, false, ON), None);
    }

    /// KD-200: the Scene's switch on its way to Windows, as the tray says it.
    #[test]
    fn a_scene_s_switch_made_out_of_reach_stays_the_scene_s() {
        const SENT: QuietNews = QuietNews {
            pending: true,
            ..ON
        };
        let night = || {
            let mut quiet = SceneQuiet::default();
            assert_eq!(quiet.want(NIGHT, true, STARTING), None);
            assert_eq!(quiet.heard(own(false)).ask, Some(QuietAsk::On));
            assert_eq!(quiet.heard(own(true)), Heard::default());
            quiet
        };
        // Off in Windows: sent, confirmed, and taken back after Night.
        let mut quiet = night();
        quiet.reached(false);
        assert_eq!(quiet.heard(SENT), Heard::default());
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));
        // Confirmed before the tray had said that it waits.
        let mut quiet = night();
        quiet.reached(false);
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));
        // Night left while it is on its way.
        let mut quiet = night();
        quiet.reached(false);
        assert_eq!(quiet.heard(SENT), Heard::default());
        assert_eq!(quiet.want(None, false, SENT), None);
        assert_eq!(quiet.heard(ON).ask, Some(QuietAsk::Off));
        // Refused by Windows: nobody switched it off.
        let mut quiet = night();
        quiet.reached(false);
        assert_eq!(quiet.heard(SENT), Heard::default());
        assert_eq!(quiet.heard(OFF), Heard::default());
        // On in Windows already: the user's, so it stays after Night.
        let mut quiet = night();
        quiet.reached(true);
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.want(None, false, ON), None);
        // Off by hand in Night before Windows was there: it stays off.
        let mut quiet = night();
        assert!(quiet.by_hand(false, own(true)));
        assert_eq!(quiet.heard(own(false)), Heard::default());
        quiet.reached(false);
        assert_eq!(quiet.heard(WAITING), Heard::default());
        assert_eq!(quiet.heard(OFF), Heard::default());
        assert!(!quiet.take_over());
        // On by hand with no Scene: a Scene that comes and goes leaves it.
        let mut quiet = SceneQuiet::default();
        assert!(!quiet.by_hand(true, own(false)));
        quiet.reached(false);
        assert_eq!(quiet.heard(SENT), Heard::default());
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.want(NIGHT, true, ON), None);
        assert_eq!(quiet.want(None, false, ON), None);
    }

    #[test]
    fn off_by_hand_in_a_scene_it_stays_off_until_the_scene_is_left() {
        let left_off = Heard {
            ask: None,
            left_off: true,
        };
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(ON), Heard::default());
        // With the tile: Windows says it is off a moment later.
        assert!(!quiet.by_hand(false, ON));
        assert_eq!(quiet.heard(WAITING), Heard::default());
        assert_eq!(quiet.heard(OFF), left_off);
        // Asked again before that is saved, and once it is.
        assert_eq!(quiet.want(NIGHT, true, OFF), None);
        assert_eq!(quiet.want(NIGHT, false, OFF), None);
        // The next Scene starts anew, also when the save came too late.
        let stream = Some(SceneId::Stream);
        assert_eq!(quiet.want(stream, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.heard(OFF), left_off, "in Windows itself");
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
    }

    #[test]
    fn only_a_switch_that_happened_counts() {
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        // Dropped by quiet.rs while Windows hasn't answered.
        assert!(!quiet.by_hand(false, WAITING));
        assert_eq!(quiet.heard(ON), Heard::default());
        assert_eq!(quiet.want(None, false, ON), Some(QuietAsk::Off));
        // Refused by Windows: it was never on, so nobody switched it off.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, OFF), Some(QuietAsk::On));
        assert_eq!(quiet.heard(WAITING), Heard::default());
        assert_eq!(quiet.heard(OFF), Heard::default());
        // Kaleo's own quiet has no news from Windows: the tile says it.
        let mut quiet = SceneQuiet::default();
        assert_eq!(quiet.want(NIGHT, true, own(false)), Some(QuietAsk::On));
        assert_eq!(quiet.heard(own(true)), Heard::default());
        assert!(quiet.by_hand(false, own(true)));
        assert_eq!(quiet.heard(own(false)), Heard::default());
        assert_eq!(quiet.heard(OFF), Heard::default(), "still off by hand");
    }

    #[test]
    fn left_off_is_in_the_file_until_the_scene_is_left() {
        let mut settings = desk();
        settings.switch_scene(NIGHT, AREA, 0);
        assert!(settings.scenes.quiet());
        settings.scenes.quiet_off = true;
        assert!(!settings.scenes.quiet());
        let doc = serde_json::to_value(&settings).unwrap();
        assert_eq!(doc["scenes"]["quietOff"], true);
        let (mut read, _) = migrate(doc).unwrap();
        assert_eq!(read, settings);
        read.switch_scene(Some(SceneId::Stream), AREA, 0);
        assert!(read.scenes.quiet());
        assert_eq!(
            serde_json::to_value(&read).unwrap()["scenes"].get("quietOff"),
            None
        );
    }
}
