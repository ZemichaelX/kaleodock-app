//! Scenes that turn on by themselves: with an app, at a time, and Game with
//! a full-screen game. Pure logic; the app says what holds now
//! (`src-tauri/src/scenes/auto.rs`).
//!
//! The rules:
//! - A full-screen game goes before an app, and an app before a time. Of
//!   two alike, the one that began last wins.
//! - When the last reason ends, what was on before the first comes back.
//! - A switch by hand wins until the reason has ended and begun again, also
//!   after a restart: what it turned down is saved with its reason
//!   ([`Cause`]) and counts at the start only while that same reason holds.

use serde::{Deserialize, Serialize};

use super::{SceneId, ScenesSettings};
use crate::hours;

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

    fn holds(&self, open: &[String], now: u32) -> Option<Reason> {
        match self {
            Self::App { key, .. } => open.contains(key).then(|| Reason::App { key: key.clone() }),
            Self::Time { from, to } => {
                hours::began(now, *from, *to).map(|began| Reason::Time { began })
            }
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

/// What holds, told apart from the next time something like it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Reason {
    /// The hours that began then, in local minutes since 1970
    /// ([`hours::began`]).
    Time { began: u32 },
    /// The open app's key.
    App { key: String },
    /// The game's key in the dock; left out while Windows only says that
    /// some game draws the screen.
    Game {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
    },
}

/// A reason for a Scene to be on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cause {
    pub scene: SceneId,
    pub reason: Reason,
}

impl Cause {
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self.reason {
            Reason::Time { .. } => Kind::Time,
            Reason::App { .. } => Kind::App,
            Reason::Game { .. } => Kind::Game,
        }
    }

    /// Whether `now` is this one, still there: not one like it that began
    /// after it ended. A game not known by its key may be any.
    fn goes_on_as(&self, now: &Self) -> bool {
        self.scene == now.scene
            && match (&self.reason, &now.reason) {
                (Reason::Game { key: was }, Reason::Game { key: is }) => {
                    was.is_none() || is.is_none() || was == is
                }
                (was, is) => was == is,
            }
    }

    fn is_like(&self, now: &Self) -> bool {
        self.scene == now.scene && self.kind() == now.kind()
    }
}

/// A game that filled the screen and still runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playing {
    /// The app it is, known as a game. `None` when Windows only says that a
    /// game draws the screen: then it is over when the screen is free.
    pub key: Option<String>,
}

/// The reasons that hold now: `open` has the keys of the open apps, `now`
/// is the local time in minutes since 1970.
#[must_use]
pub fn causes(
    scenes: &ScenesSettings,
    open: &[String],
    now: u32,
    game: Option<&Playing>,
) -> Vec<Cause> {
    let mut found: Vec<Cause> = SceneId::ALL
        .into_iter()
        .filter_map(|scene| {
            let when = scenes.scenes.get(&scene)?.when.as_ref()?;
            let reason = when.holds(open, now)?;
            Some(Cause { scene, reason })
        })
        .collect();
    if let Some(Playing { key }) = game.filter(|_| scenes.games) {
        found.push(Cause {
            scene: SceneId::Game,
            reason: Reason::Game { key: key.clone() },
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    cause: Cause,
    /// The user switched since it began.
    turned_down: bool,
}

/// The reasons that hold, in the order they began.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Auto {
    held: Vec<Held>,
}

impl Auto {
    /// At the start, with what the user had turned down before it
    /// ([`ScenesSettings::turned_down`]). What no longer holds goes at the
    /// first look, as any other does.
    #[must_use]
    pub fn new(turned_down: &[Cause]) -> Self {
        let mut auto = Self::default();
        auto.by_hand(turned_down);
        auto
    }

    /// What the user has turned down, to be saved.
    #[must_use]
    pub fn turned_down(&self) -> Vec<Cause> {
        let held = self.held.iter().filter(|one| one.turned_down);
        held.map(|one| one.cause.clone()).collect()
    }

    /// What holds now.
    pub fn see(&mut self, causes: &[Cause]) {
        self.take(causes, false, Cause::goes_on_as);
    }

    /// What holds now that the user changed when Scenes turn on. What only
    /// holds because of that waits for its next beginning: nothing switches
    /// while times are being typed.
    pub fn edited(&mut self, causes: &[Cause]) {
        self.take(causes, true, Cause::is_like);
    }

    fn take(&mut self, causes: &[Cause], turned_down: bool, same: fn(&Cause, &Cause) -> bool) {
        self.held.retain_mut(|one| {
            let now = causes.iter().find(|now| same(&one.cause, now));
            if let Some(now) = now
                && now.reason != (Reason::Game { key: None })
            {
                one.cause = now.clone();
            }
            now.is_some()
        });
        self.add(causes, turned_down);
    }

    fn add(&mut self, causes: &[Cause], turned_down: bool) {
        for cause in causes {
            if !self.held.iter().any(|one| one.cause.goes_on_as(cause)) {
                self.held.push(Held {
                    cause: cause.clone(),
                    turned_down,
                });
            }
        }
    }

    /// Whether something that held no longer does, with `causes` now.
    #[must_use]
    pub fn loses(&self, causes: &[Cause]) -> bool {
        let gone = |one: &Held| !causes.iter().any(|now| one.cause.goes_on_as(now));
        self.held.iter().any(gone)
    }

    /// The user switched, with `causes` now: also what no look has seen
    /// yet is turned down.
    pub fn by_hand(&mut self, causes: &[Cause]) {
        self.add(causes, true);
        for one in &mut self.held {
            one.turned_down = true;
        }
    }

    /// The switch to make with `on` on and `back` to go back to.
    #[must_use]
    pub fn next(&self, on: Option<SceneId>, back: Option<Back>) -> Option<Move> {
        // The last of those that win alike.
        let best = self
            .held
            .iter()
            .filter(|one| !one.turned_down)
            .max_by_key(|one| one.cause.kind())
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
#[allow(clippy::unwrap_used, reason = "a test")]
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

    /// Some day; the next one is a `DAY` later.
    const TODAY: u32 = 20_000 * DAY;

    /// The desk as the app keeps it, with the switches made.
    struct Desk {
        rules: ScenesSettings,
        auto: Auto,
        found: Vec<Cause>,
    }

    impl Desk {
        fn new() -> Self {
            Self {
                rules: rules(),
                auto: Auto::default(),
                found: Vec::new(),
            }
        }

        fn now(&mut self, open: &[&str], minute: u32, game: bool) -> Option<SceneId> {
            self.at(open, TODAY + minute, game.then_some("game"))
        }

        fn at(&mut self, open: &[&str], now: u32, game: Option<&str>) -> Option<SceneId> {
            let open: Vec<String> = open.iter().map(|key| (*key).to_owned()).collect();
            let game = game.map(|key| Playing {
                // "?" is one that only Windows knows of.
                key: (key != "?").then(|| key.to_owned()),
            });
            self.found = causes(&self.rules, &open, now, game.as_ref());
            self.auto.see(&self.found);
            while let Some(to) = self.auto.next(self.rules.on, self.rules.back) {
                (self.rules.on, self.rules.back) = (to.to, to.back);
            }
            self.rules.turned_down = self.auto.turned_down();
            self.rules.on
        }

        fn hand(&mut self, to: Option<SceneId>) {
            self.auto.by_hand(&self.found);
            self.rules.turned_down = self.auto.turned_down();
            (self.rules.on, self.rules.back) = (to, None);
        }

        /// Quits and starts again, with only what the file has.
        fn restart(&mut self) {
            let file = serde_json::to_string(&self.rules).unwrap();
            self.rules = serde_json::from_str(&file).unwrap();
            self.auto = Auto::new(&self.rules.turned_down);
            self.found = Vec::new();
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
        assert!((0..DAY).all(|minute| never.holds(&[], minute).is_none()));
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

    /// KD-109: with an app, at a time and with a game.
    #[test]
    fn a_scene_left_by_hand_stays_left_over_a_restart() {
        let late = TODAY + 23 * 60;
        let reasons: [(&[&str], u32, Option<&str>, SceneId); 4] = [
            (&["code"], TODAY + NOON, None, SceneId::Code),
            (&[], late, None, SceneId::Night),
            (&["game"], TODAY + NOON, Some("game"), SceneId::Game),
            (&[], TODAY + NOON, Some("?"), SceneId::Game),
        ];
        for (open, now, game, scene) in reasons {
            for to in [None, Some(SceneId::Chill)] {
                let mut desk = Desk::new();
                assert_eq!(desk.at(open, now, game), Some(scene));
                desk.hand(to);
                for _ in 0..3 {
                    desk.restart();
                    assert_eq!(desk.at(open, now, game), to, "{scene:?}");
                }
                // Ended and begun again, in this run.
                assert_eq!(desk.at(&[], TODAY + NOON, None), to);
                assert!(desk.rules.turned_down.is_empty());
                assert_eq!(desk.at(open, now, game), Some(scene));
                desk.restart();
                assert_eq!(desk.at(open, now, game), Some(scene));
            }
        }
    }

    #[test]
    fn what_ended_while_kaleo_was_closed_begins_again() {
        let mut desk = Desk::new();
        desk.at(&["code"], TODAY + NOON, None);
        desk.hand(None);
        desk.restart();
        assert_eq!(desk.at(&[], TODAY + NOON, None), None);
        assert_eq!(desk.at(&["code"], TODAY + NOON, None), Some(SceneId::Code));
        // Another night, and another game.
        let mut desk = Desk::new();
        desk.at(&[], TODAY + 23 * 60, None);
        desk.hand(None);
        desk.restart();
        assert_eq!(desk.at(&[], TODAY + DAY + 60, None), None, "the same");
        desk.restart();
        assert_eq!(
            desk.at(&[], TODAY + DAY + 23 * 60, None),
            Some(SceneId::Night)
        );
        let mut desk = Desk::new();
        desk.at(&[], TODAY + NOON, Some("one"));
        desk.hand(None);
        desk.restart();
        assert_eq!(desk.at(&[], TODAY + NOON, Some("two")), Some(SceneId::Game));
    }

    /// Everything else that was turned down stays so too: Code closes after
    /// the restart, and Night is still on the clock.
    #[test]
    fn a_reason_behind_another_stays_turned_down_as_well() {
        let late = TODAY + 23 * 60;
        let mut desk = Desk::new();
        desk.at(&["code"], late, None);
        desk.hand(Some(SceneId::Chill));
        desk.restart();
        assert_eq!(desk.at(&["code"], late, None), Some(SceneId::Chill));
        assert_eq!(desk.at(&[], late, None), Some(SceneId::Chill));
    }

    #[test]
    fn a_switch_right_after_the_start_counts_before_the_first_look() {
        let mut desk = Desk::new();
        desk.at(&["code"], TODAY + NOON, None);
        let found = desk.found.clone();
        desk.restart();
        desk.found = found;
        desk.hand(None);
        assert_eq!(desk.at(&["code"], TODAY + NOON, None), None);
    }

    #[test]
    fn a_game_that_turns_out_to_be_a_known_one_is_the_same() {
        let mut desk = Desk::new();
        desk.at(&[], TODAY + NOON, Some("?"));
        desk.hand(None);
        assert_eq!(desk.at(&["game"], TODAY + NOON, Some("game")), None);
        desk.restart();
        assert_eq!(desk.at(&["game"], TODAY + NOON, Some("game")), None);
        assert_eq!(desk.at(&["game"], TODAY + NOON, Some("?")), None);
        assert_eq!(
            desk.at(&["two"], TODAY + NOON, Some("two")),
            Some(SceneId::Game)
        );
    }

    /// The PC slept from one night into the next.
    #[test]
    fn the_next_night_begins_again_without_a_look_in_between() {
        let mut desk = Desk::new();
        desk.at(&[], TODAY + 23 * 60, None);
        desk.hand(None);
        assert_eq!(
            desk.at(&[], TODAY + DAY + 23 * 60, None),
            Some(SceneId::Night)
        );
    }

    #[test]
    fn new_hours_for_what_was_turned_down_keep_it_so() {
        let mut desk = Desk::new();
        let late = TODAY + 23 * 60;
        desk.at(&[], late, None);
        desk.hand(None);
        desk.rules.scene_mut(SceneId::Night).when = Some(night(21 * 60, 6 * 60));
        desk.auto.edited(&causes(&desk.rules, &[], late, None));
        desk.rules.turned_down = desk.auto.turned_down();
        assert_eq!(desk.at(&[], late, None), None);
        desk.restart();
        assert_eq!(desk.at(&[], late, None), None);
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
        desk.auto
            .edited(&causes(&desk.rules, &[], TODAY + NOON, None));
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
