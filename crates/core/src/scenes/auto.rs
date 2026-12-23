//! Scenes that turn on by themselves: with an app, at a time, and Game with
//! a full-screen game. Pure logic; the app says what holds now
//! (`src-tauri/src/scenes/auto.rs`).
//!
//! The rules:
//! - A full-screen game goes before an app, and an app before a time. Of
//!   two alike, the one that began last wins.
//! - When the last reason ends, what was on before the first comes back.
//! - A switch by hand wins: what holds then doesn't switch again until it
//!   has ended and begun anew.

use serde::{Deserialize, Serialize};

use super::{SceneId, ScenesSettings};

const DAY: u32 = 24 * 60;

/// When a Scene turns on by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum When {
    /// While this app is open: its key in the dock, and its name to show.
    App { key: String, name: String },
    /// Between two times of day, in minutes since midnight. `to` before
    /// `from` is the next day; the two the same is never.
    Time { from: u32, to: u32 },
}

impl When {
    /// A time of day stays one, whatever the page or a hand edit says.
    #[must_use]
    pub fn checked(self) -> Self {
        match self {
            Self::Time { from, to } => Self::Time {
                from: from % DAY,
                to: to % DAY,
            },
            app @ Self::App { .. } => app,
        }
    }

    fn holds(&self, open: &[String], minute: u32) -> bool {
        match self {
            Self::App { key, .. } => open.contains(key),
            Self::Time { from, to } if from <= to => (*from..*to).contains(&minute),
            Self::Time { from, to } => minute >= *from || minute < *to,
        }
    }
}

/// What was on before a Scene turned on by itself, to go back to: `None`
/// is the Desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Back {
    pub to: Option<SceneId>,
}

/// In the order they win.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Time,
    App,
    Game,
}

/// A reason for a Scene to be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cause {
    pub kind: Kind,
    pub scene: SceneId,
}

/// The reasons that hold now: `open` has the keys of the open apps,
/// `minute` is the time since midnight, `game` a game that filled the
/// screen and still runs.
#[must_use]
pub fn causes(scenes: &ScenesSettings, open: &[String], minute: u32, game: bool) -> Vec<Cause> {
    let mut found: Vec<Cause> = SceneId::ALL
        .into_iter()
        .filter_map(|scene| {
            let when = scenes.scenes.get(&scene)?.when.as_ref()?;
            let kind = match when {
                When::App { .. } => Kind::App,
                When::Time { .. } => Kind::Time,
            };
            when.holds(open, minute).then_some(Cause { kind, scene })
        })
        .collect();
    if game && scenes.games {
        found.push(Cause {
            kind: Kind::Game,
            scene: SceneId::Game,
        });
    }
    found
}

/// Whether any Scene has a time, so the clock is worth a look.
#[must_use]
pub fn timed(scenes: &ScenesSettings) -> bool {
    scenes
        .scenes
        .values()
        .any(|scene| matches!(scene.when, Some(When::Time { .. })))
}

/// A switch to make, and what to go back to after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub to: Option<SceneId>,
    pub back: Option<Back>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    cause: Cause,
    /// The user switched since it began.
    passed: bool,
}

/// The reasons that hold, in the order they began.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Auto {
    held: Vec<Held>,
}

impl Auto {
    /// What holds now.
    pub fn see(&mut self, causes: &[Cause]) {
        self.take(causes, false);
    }

    /// What holds now that the user changed when Scenes turn on. What only
    /// holds because of that waits for its next beginning: nothing switches
    /// while times are being typed.
    pub fn edited(&mut self, causes: &[Cause]) {
        self.take(causes, true);
    }

    fn take(&mut self, causes: &[Cause], passed: bool) {
        self.held.retain(|one| causes.contains(&one.cause));
        for &cause in causes {
            if !self.held.iter().any(|one| one.cause == cause) {
                self.held.push(Held { cause, passed });
            }
        }
    }

    /// Whether something that held no longer does, with `causes` now.
    #[must_use]
    pub fn loses(&self, causes: &[Cause]) -> bool {
        self.held.iter().any(|one| !causes.contains(&one.cause))
    }

    /// The user switched.
    pub fn by_hand(&mut self) {
        for one in &mut self.held {
            one.passed = true;
        }
    }

    /// The switch to make with `on` on and `back` to go back to.
    #[must_use]
    pub fn next(&self, on: Option<SceneId>, back: Option<Back>) -> Option<Move> {
        // The last of those that win alike.
        let best = self
            .held
            .iter()
            .filter(|one| !one.passed)
            .max_by_key(|one| one.cause.kind)
            .map(|one| one.cause.scene);
        match (best, back) {
            // On already: by hand, so it stays when the reason ends.
            (Some(scene), _) if on == Some(scene) => None,
            (Some(scene), back) => Some(Move {
                to: Some(scene),
                back: Some(back.unwrap_or(Back { to: on })),
            }),
            (None, Some(back)) => Some(Move {
                to: back.to,
                back: None,
            }),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: u32 = 12 * 60;

    fn app(key: &str) -> When {
        When::App {
            key: key.into(),
            name: key.into(),
        }
    }

    fn night(from: u32, to: u32) -> When {
        When::Time { from, to }
    }

    fn rules() -> ScenesSettings {
        let mut scenes = ScenesSettings::default();
        scenes.scene_mut(SceneId::Code).when = Some(app("code"));
        scenes.scene_mut(SceneId::Create).when = Some(app("figma"));
        scenes.scene_mut(SceneId::Night).when = Some(night(22 * 60, 7 * 60));
        scenes
    }

    /// The desk as the app keeps it, with the switches made.
    struct Desk {
        rules: ScenesSettings,
        auto: Auto,
    }

    impl Desk {
        fn new() -> Self {
            Self {
                rules: rules(),
                auto: Auto::default(),
            }
        }

        fn now(&mut self, open: &[&str], minute: u32, game: bool) -> Option<SceneId> {
            let open: Vec<String> = open.iter().map(|key| (*key).to_owned()).collect();
            self.auto.see(&causes(&self.rules, &open, minute, game));
            while let Some(to) = self.auto.next(self.rules.on, self.rules.back) {
                (self.rules.on, self.rules.back) = (to.to, to.back);
            }
            self.rules.on
        }

        fn hand(&mut self, to: Option<SceneId>) {
            self.auto.by_hand();
            (self.rules.on, self.rules.back) = (to, None);
        }
    }

    #[test]
    fn an_app_brings_its_scene_and_closing_it_brings_back_what_was_on() {
        let mut desk = Desk::new();
        desk.hand(Some(SceneId::Focus));
        assert_eq!(desk.now(&["mail"], NOON, false), Some(SceneId::Focus));
        assert_eq!(
            desk.now(&["mail", "code"], NOON, false),
            Some(SceneId::Code)
        );
        assert_eq!(desk.now(&["mail"], NOON, false), Some(SceneId::Focus));
        assert_eq!(desk.rules.back, None);
    }

    #[test]
    fn a_time_past_midnight_begins_and_ends() {
        let mut desk = Desk::new();
        assert_eq!(desk.now(&[], 22 * 60 - 1, false), None);
        assert_eq!(desk.now(&[], 22 * 60, false), Some(SceneId::Night));
        assert_eq!(desk.now(&[], 3 * 60, false), Some(SceneId::Night));
        assert_eq!(desk.now(&[], 7 * 60, false), None);
        let never = night(60, 60);
        assert!((0..DAY).all(|minute| !never.holds(&[], minute)));
    }

    #[test]
    fn a_game_goes_before_an_app_and_an_app_before_a_time() {
        let mut desk = Desk::new();
        let late = 23 * 60;
        assert_eq!(desk.now(&["code"], NOON, true), Some(SceneId::Game));
        // Night begins in the middle of the game: the game goes on.
        assert_eq!(desk.now(&["code"], late, true), Some(SceneId::Game));
        assert_eq!(desk.now(&["code"], late, false), Some(SceneId::Code));
        assert_eq!(desk.now(&[], late, false), Some(SceneId::Night));
        assert_eq!(desk.now(&[], NOON, false), None);
    }

    #[test]
    fn of_two_apps_the_one_opened_last_wins() {
        let mut desk = Desk::new();
        desk.now(&["figma"], NOON, false);
        assert_eq!(
            desk.now(&["figma", "code"], NOON, false),
            Some(SceneId::Code)
        );
        assert_eq!(desk.now(&["figma"], NOON, false), Some(SceneId::Create));
        assert_eq!(desk.now(&[], NOON, false), None);
    }

    #[test]
    fn a_switch_by_hand_wins_until_the_app_is_opened_again() {
        let mut desk = Desk::new();
        desk.now(&["code"], NOON, false);
        desk.hand(None);
        assert_eq!(desk.now(&["code"], NOON, false), None);
        desk.hand(Some(SceneId::Chill));
        assert_eq!(desk.now(&[], NOON, false), Some(SceneId::Chill));
        assert_eq!(desk.now(&["code"], NOON, false), Some(SceneId::Code));
        assert_eq!(desk.now(&[], NOON, false), Some(SceneId::Chill));
    }

    #[test]
    fn a_scene_on_by_hand_stays_when_its_app_closes() {
        let mut desk = Desk::new();
        desk.hand(Some(SceneId::Code));
        assert_eq!(desk.now(&["code"], NOON, false), Some(SceneId::Code));
        assert_eq!(desk.now(&[], NOON, false), Some(SceneId::Code));
        // Its key pressed while it is on by itself: from then on it stays.
        let mut desk = Desk::new();
        desk.now(&["code"], NOON, false);
        desk.hand(Some(SceneId::Code));
        assert_eq!(desk.now(&[], NOON, false), Some(SceneId::Code));
    }

    #[test]
    fn a_start_with_the_app_closed_meanwhile_goes_back() {
        let mut desk = Desk::new();
        desk.rules.on = Some(SceneId::Code);
        desk.rules.back = Some(Back { to: None });
        assert_eq!(desk.now(&[], NOON, false), None);
    }

    #[test]
    fn typing_a_time_that_is_now_switches_nothing() {
        let mut desk = Desk::new();
        desk.now(&[], NOON, false);
        desk.rules.scene_mut(SceneId::Night).when = Some(night(NOON - 60, NOON + 60));
        desk.auto.edited(&causes(&desk.rules, &[], NOON, false));
        assert_eq!(desk.now(&[], NOON, false), None);
        assert_eq!(desk.now(&[], NOON + 60, false), None);
        assert_eq!(desk.now(&[], NOON, false), Some(SceneId::Night));
    }

    #[test]
    fn a_full_screen_game_switches_only_if_it_may() {
        let mut desk = Desk::new();
        desk.rules.games = false;
        assert_eq!(desk.now(&[], NOON, true), None);
    }

    #[test]
    fn the_clock_is_only_looked_at_for_a_time() {
        assert!(!timed(&ScenesSettings::default()));
        assert!(timed(&rules()));
    }

    #[test]
    fn a_time_out_of_the_day_is_brought_into_it() {
        assert_eq!(night(DAY + 5, 7).checked(), night(5, 7));
    }
}
