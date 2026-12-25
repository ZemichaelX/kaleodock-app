//! Scenes that turn on by themselves: with an app, at a time, and Game with
//! a full-screen game. Pure logic; the app says what holds now
//! (`src-tauri/src/scenes/auto.rs`).
//!
//! The rules:
//! - A full-screen game goes before an app, and an app before a time. Of
//!   two alike, the one that began last wins, also after a restart
//!   (KD-118): their order is saved ([`ScenesSettings::began`]), and what
//!   is new at the start began after them.
//! - When the last reason ends, what was on before the first comes back.
//! - A switch by hand wins until the reason has ended and begun again, also
//!   after a restart: what it turned down is saved with its reason
//!   ([`Cause`]) and counts at the start only while that same reason holds.
//! - A Scene that went because its reason ended doesn't come back for the
//!   same one within a minute ([`REST`]), whatever the reason does
//!   (KD-117). One that goes twice in a row as soon as it is on stays away
//!   until its reason has been gone for that long.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::open::Open;
use super::{SceneId, ScenesSettings};
use crate::apps::Identity;
use crate::hours;

const DAY: u32 = 24 * 60;

/// How long a Scene that turned itself off stays off for the same reason.
pub const REST: Duration = Duration::from_mins(1);
/// Gone again this soon, a Scene may well have ended its own reason.
const SHORT: Duration = Duration::from_secs(10);
/// So often in a row, and it isn't tried again.
const SHORT_TOO_OFTEN: u8 = 2;

/// When a Scene turns on by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum When {
    /// While this app is open: its key in the dock, and its name to show.
    App {
        key: String,
        name: String,
        /// What its pin knew, once one was taken off.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pin: Option<Identity>,
    },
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

    fn holds(&self, open: &Open, now: u32) -> Option<Reason> {
        match self {
            Self::App { key, pin, .. } => open
                .has_app(key, pin.as_ref())
                .then(|| Reason::App { key: key.clone() }),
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

/// The reasons that hold now: `now` is the local time in minutes since
/// 1970.
#[must_use]
pub fn causes(
    scenes: &ScenesSettings,
    open: &Open,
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
    // New at the same look, the time that began last comes last.
    found.sort_by_key(|cause| match cause.reason {
        Reason::Time { began } => began,
        _ => u32::MAX,
    });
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
    /// The user switched since it began, or it isn't tried again.
    turned_down: bool,
    /// Its Scene is on for it since then.
    shown: Option<Instant>,
    /// It turns its Scene on from then: it was on and gone just before.
    waits: Option<Instant>,
    /// How often in a row its Scene was gone as soon as it was on.
    short: u8,
}

impl Held {
    fn new(cause: Cause, turned_down: bool) -> Self {
        Self {
            cause,
            turned_down,
            shown: None,
            waits: None,
            short: 0,
        }
    }

    fn is_due(&self, now: Instant) -> bool {
        !self.turned_down && self.waits.is_none_or(|until| until <= now)
    }

    /// What to remember of it once it no longer holds.
    fn ended(self, now: Instant) -> Option<Rest> {
        let mut short = self.short;
        let until = match self.shown {
            Some(since) => {
                short = if now.duration_since(since) < SHORT {
                    short.saturating_add(1)
                } else {
                    0
                };
                now + REST
            }
            None if short >= SHORT_TOO_OFTEN => now + REST,
            None => self.waits?,
        };
        Some(Rest {
            cause: self.cause,
            until,
            short,
        })
    }
}

/// A reason that ended with its Scene on: until then it doesn't turn that
/// on again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rest {
    cause: Cause,
    until: Instant,
    short: u8,
}

/// The reasons that hold, in the order they began.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Auto {
    held: Vec<Held>,
    rests: Vec<Rest>,
}

impl Auto {
    /// At the start, with what held before it and what of that the user had
    /// turned down. What no longer holds goes at the first look, as any
    /// other does.
    #[must_use]
    pub fn new(scenes: &ScenesSettings) -> Self {
        let mut auto = Self::default();
        auto.add(&scenes.began, false);
        auto.add(&scenes.turned_down, true);
        for one in &mut auto.held {
            one.turned_down = scenes.turned_down.contains(&one.cause);
        }
        auto
    }

    /// Everything that holds, in the order it began, to be saved.
    #[must_use]
    pub fn began(&self) -> Vec<Cause> {
        self.held.iter().map(|one| one.cause.clone()).collect()
    }

    /// Writes down in `scenes` what the next start has to know.
    pub fn note(&self, scenes: &mut ScenesSettings) {
        scenes.began = self.began();
        scenes.turned_down = self.turned_down();
    }

    /// Whether `scenes` has it as it is.
    #[must_use]
    pub fn is_noted(&self, scenes: &ScenesSettings) -> bool {
        scenes.began == self.began() && scenes.turned_down == self.turned_down()
    }

    /// What the user has turned down, to be saved.
    #[must_use]
    pub fn turned_down(&self) -> Vec<Cause> {
        let held = self.held.iter().filter(|one| one.turned_down);
        held.map(|one| one.cause.clone()).collect()
    }

    /// What holds now, at `now`.
    pub fn see(&mut self, causes: &[Cause], now: Instant) {
        self.rests.retain(|rest| rest.until > now);
        let gone = self.take(causes, Cause::goes_on_as);
        let gone = gone.into_iter().filter_map(|one| one.ended(now));
        self.rests.extend(gone.filter(|rest| rest.until > now));
        self.add(causes, false);
        if let Some(best) = self.best(now)
            && let Some(one) = self.held.get_mut(best)
        {
            one.shown.get_or_insert(now);
        }
    }

    /// How long until something that holds may turn its Scene on.
    #[must_use]
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let waits = self.held.iter().filter(|one| !one.turned_down);
        waits
            .filter_map(|one| one.waits?.checked_duration_since(now))
            .filter(|left| !left.is_zero())
            .min()
    }

    /// What holds now that the user changed when Scenes turn on. What only
    /// holds because of that waits for its next beginning: nothing switches
    /// while times are being typed.
    pub fn edited(&mut self, causes: &[Cause]) {
        self.take(causes, Cause::is_like);
        self.add(causes, true);
    }

    /// Takes out what no longer holds, and returns it.
    fn take(&mut self, causes: &[Cause], same: fn(&Cause, &Cause) -> bool) -> Vec<Held> {
        let gone = self.held.extract_if(.., |one| {
            let now = causes.iter().find(|now| same(&one.cause, now));
            if let Some(now) = now
                && now.reason != (Reason::Game { key: None })
            {
                one.cause = now.clone();
            }
            now.is_none()
        });
        gone.collect()
    }

    fn add(&mut self, causes: &[Cause], turned_down: bool) {
        for cause in causes {
            if self.held.iter().any(|one| one.cause.goes_on_as(cause)) {
                continue;
            }
            let mut one = Held::new(cause.clone(), turned_down);
            if let Some(at) = self
                .rests
                .iter()
                .position(|rest| rest.cause.goes_on_as(cause))
            {
                let rest = self.rests.swap_remove(at);
                one.waits = Some(rest.until);
                one.short = rest.short;
                one.turned_down |= rest.short >= SHORT_TOO_OFTEN;
            }
            self.held.push(one);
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
            *one = Held::new(one.cause.clone(), true);
        }
    }

    /// Which one wins: of those alike, the last.
    fn best(&self, now: Instant) -> Option<usize> {
        let due = self.held.iter().enumerate();
        due.filter(|(_, one)| one.is_due(now))
            .max_by_key(|(_, one)| one.cause.kind())
            .map(|(at, _)| at)
    }

    /// What kind of reason wins now.
    #[must_use]
    pub fn kind(&self, now: Instant) -> Option<Kind> {
        let best = self.best(now).and_then(|at| self.held.get(at));
        best.map(|one| one.cause.kind())
    }

    /// The switch to make with `on` on and `back` to go back to.
    #[must_use]
    pub fn next(&self, on: Option<SceneId>, back: Option<Back>, now: Instant) -> Option<Move> {
        let best = self.best(now).and_then(|at| self.held.get(at));
        let best = best.map(|one| one.cause.scene);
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
            pin: None,
        }
    }

    /// Windows of apps with these IDs.
    fn windows(open: &[&str]) -> Vec<Identity> {
        let app = |id: &&str| Identity {
            aumid: Some((*id).to_owned()),
            exe: None,
        };
        open.iter().map(app).collect()
    }

    fn closed() -> Open {
        Open::default()
    }

    fn night(from: u32, to: u32) -> When {
        When::Time { from, to }
    }

    fn rules() -> ScenesSettings {
        let mut scenes = ScenesSettings::default();
        scenes.scene_mut(SceneId::Code).when = Some(app("aumid:code"));
        scenes.scene_mut(SceneId::Create).when = Some(app("aumid:figma"));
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
        clock: Instant,
    }

    impl Desk {
        fn new() -> Self {
            Self {
                rules: rules(),
                auto: Auto::default(),
                found: Vec::new(),
                clock: Instant::now(),
            }
        }

        fn now(&mut self, open: &[&str], minute: u32, game: bool) -> Option<SceneId> {
            self.at(open, TODAY + minute, game.then_some("game"))
        }

        /// A look, long after the one before.
        fn at(&mut self, open: &[&str], now: u32, game: Option<&str>) -> Option<SceneId> {
            self.clock += 2 * REST;
            self.look(open, now, game)
        }

        /// A look `after` the one before.
        fn soon(&mut self, open: &[&str], after: Duration) -> Option<SceneId> {
            self.clock += after;
            self.look(open, TODAY + NOON, None)
        }

        fn look(&mut self, open: &[&str], now: u32, game: Option<&str>) -> Option<SceneId> {
            let open = Open::new(&windows(open), &[]);
            let game = game.map(|key| Playing {
                // "?" is one that only Windows knows of.
                key: (key != "?").then(|| key.to_owned()),
            });
            self.found = causes(&self.rules, &open, now, game.as_ref());
            self.auto.see(&self.found, self.clock);
            while let Some(to) = self.auto.next(self.rules.on, self.rules.back, self.clock) {
                (self.rules.on, self.rules.back) = (to.to, to.back);
            }
            self.auto.note(&mut self.rules);
            self.rules.on
        }

        fn hand(&mut self, to: Option<SceneId>) {
            self.auto.by_hand(&self.found);
            self.auto.note(&mut self.rules);
            (self.rules.on, self.rules.back) = (to, None);
        }

        /// Quits and starts again, with only what the file has.
        fn restart(&mut self) {
            let file = serde_json::to_string(&self.rules).unwrap();
            self.rules = serde_json::from_str(&file).unwrap();
            self.auto = Auto::new(&self.rules);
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
        assert!((0..DAY).all(|minute| never.holds(&closed(), minute).is_none()));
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

    /// KD-118: Create comes after Code in the list of Scenes, so without
    /// the order saved it would win at every start.
    #[test]
    fn of_two_apps_the_one_opened_last_wins_after_a_restart_too() {
        let create = Some(SceneId::Create);
        let code = Some(SceneId::Code);
        for (first, last, wins) in [("figma", "code", code), ("code", "figma", create)] {
            let mut desk = Desk::new();
            desk.now(&[first], NOON, false);
            assert_eq!(desk.now(&["code", "figma"], NOON, false), wins);
            for _ in 0..3 {
                desk.restart();
                assert_eq!(desk.now(&["code", "figma"], NOON, false), wins);
            }
            // And the first again once the last is closed.
            assert_ne!(desk.now(&[first], NOON, false), wins);
            assert_eq!(desk.rules.began.len(), 1, "{last} is over");
            assert_eq!(desk.now(&[], NOON, false), None);
            assert!(desk.rules.began.is_empty());
        }
    }

    #[test]
    fn an_app_opened_while_kaleo_was_closed_came_last() {
        let mut desk = Desk::new();
        desk.now(&["figma"], NOON, false);
        desk.restart();
        let both = ["code", "figma"];
        assert_eq!(desk.now(&both, NOON, false), Some(SceneId::Code));
    }

    /// Only one of the two was turned down: the other wins, before and after.
    #[test]
    fn what_was_turned_down_stays_so_in_its_place() {
        let both = ["code", "figma"];
        let mut desk = Desk::new();
        desk.now(&["figma"], NOON, false);
        desk.hand(None);
        assert_eq!(desk.now(&both, NOON, false), Some(SceneId::Code));
        desk.restart();
        assert_eq!(desk.now(&both, NOON, false), Some(SceneId::Code));
        assert_eq!(desk.now(&["figma"], NOON, false), None);
    }

    #[test]
    fn of_two_times_the_one_that_began_last_wins_also_at_the_start() {
        let mut desk = Desk::new();
        // Focus comes before Night in the list of Scenes.
        desk.rules.scene_mut(SceneId::Focus).when = Some(night(23 * 60, 24 * 60 - 1));
        assert_eq!(desk.now(&[], 23 * 60 + 5, false), Some(SceneId::Focus));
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
        desk.auto
            .edited(&causes(&desk.rules, &closed(), late, None));
        desk.auto.note(&mut desk.rules);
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
            .edited(&causes(&desk.rules, &closed(), TODAY + NOON, None));
        assert_eq!(desk.now(&[], NOON, false), None);
        assert_eq!(desk.now(&[], NOON + 60, false), None);
        assert_eq!(desk.now(&[], NOON, false), Some(SceneId::Night));
    }

    const SEC: Duration = Duration::from_secs(1);
    /// The owner's floor, not [`REST`]: a change of that one shows here.
    const MINUTE: Duration = Duration::from_mins(1);
    const CODE: Option<SceneId> = Some(SceneId::Code);

    /// KD-117: the app is pinned on the Desktop with an ID its windows don't
    /// show, and not in the Scene that turns on with it.
    #[test]
    fn a_scene_without_its_own_apps_pin_stays_on() {
        use crate::apps::{Launch, PinnedApp};
        use crate::settings::Settings;

        let exe = r"C:\Apps\Code\Code.exe";
        let known = Identity {
            aumid: Some("Vendor.Code".into()),
            exe: Some(exe.into()),
        };
        let window = Identity {
            aumid: None,
            exe: Some(exe.into()),
        };
        let mut settings = Settings::default();
        settings.apps.pinned = vec![PinnedApp {
            name: "Code".into(),
            launch: Launch::Exe { path: exe.into() },
            identity: known.clone(),
        }];
        settings.scenes.scene_mut(SceneId::Code).when = Some(app(&known.key()));
        let (mut auto, mut now) = (Auto::default(), Instant::now());
        let mut switches = Vec::new();
        let mut look = |settings: &mut Settings, auto: &mut Auto| {
            now += 5 * SEC;
            let places = settings.scenes.places(&settings.apps.pinned);
            let open = Open::new(std::slice::from_ref(&window), &places);
            auto.see(&causes(&settings.scenes, &open, TODAY + NOON, None), now);
            if let Some(to) = auto.next(settings.scenes.on, settings.scenes.back, now) {
                settings.scenes.back = to.back;
                settings.switch_scene(to.to, (1920, 1040), 0);
                switches.push(to.to);
                // The Scene has pins of its own.
                if to.to.is_some() {
                    settings.apps.pinned.clear();
                }
            }
        };
        for _ in 0..200 {
            look(&mut settings, &mut auto);
        }
        // Unpinned everywhere, it is still the same app.
        settings.save_pins(None, Vec::new());
        for _ in 0..200 {
            look(&mut settings, &mut auto);
        }
        assert_eq!(switches, [CODE]);
    }

    /// A game that is over as soon as its Scene is on, by a cause nobody
    /// has thought of yet, comes and goes at most twice.
    #[test]
    fn a_scene_that_ends_its_own_reason_is_not_tried_for_ever() {
        for gone_after in [SEC, 3 * SEC, 9 * SEC] {
            let mut desk = Desk::new();
            let (mut on, mut times) = (None, Vec::new());
            let start = desk.clock;
            for _ in 0..2_000 {
                let open: &[&str] = if on.is_some() { &[] } else { &["code"] };
                let next = desk.soon(open, gone_after);
                if next != on && next.is_some() {
                    times.push(desk.clock.duration_since(start));
                }
                on = next;
            }
            assert_eq!(times.len(), 2, "{gone_after:?}: {times:?}");
            assert!(times[1] >= times[0] + MINUTE);
            assert_eq!(on, None);
            // By hand it still turns on, and stays.
            desk.hand(CODE);
            assert_eq!(desk.soon(&[], SEC), CODE);
        }
    }

    /// Whatever a reason does, its Scene doesn't come back within a minute.
    #[test]
    fn an_app_that_comes_and_goes_does_not_drag_its_scene_along() {
        for period in 1..90 {
            let mut desk = Desk::new();
            let (mut on, mut gone): (_, Option<Instant>) = (None, None);
            for second in 0..3_600 {
                let open: &[&str] = if second / period % 2 == 0 {
                    &["code"]
                } else {
                    &[]
                };
                let next = desk.soon(open, SEC);
                if next.is_none() && on.is_some() {
                    gone = Some(desk.clock);
                }
                if next.is_some() && on.is_none() {
                    let rested = gone.is_none_or(|gone| desk.clock.duration_since(gone) >= MINUTE);
                    assert!(rested, "every {period} s");
                }
                on = next;
            }
        }
    }

    #[test]
    fn an_app_opened_again_at_once_brings_its_scene_after_the_minute() {
        let mut desk = Desk::new();
        assert_eq!(desk.soon(&["code"], SEC), CODE);
        assert_eq!(desk.soon(&[], 60 * MINUTE), None);
        assert_eq!(desk.soon(&["code"], 20 * SEC), None);
        assert_eq!(desk.auto.wait(desk.clock), Some(40 * SEC));
        // Closed and opened once more: still the same minute.
        assert_eq!(desk.soon(&[], 5 * SEC), None);
        assert_eq!(desk.soon(&["code"], 5 * SEC), None);
        assert_eq!(desk.auto.wait(desk.clock), Some(30 * SEC));
        assert_eq!(desk.soon(&["code"], 30 * SEC), CODE);
        assert_eq!(desk.auto.wait(desk.clock), None);
        assert_eq!(desk.soon(&["code"], 60 * MINUTE), CODE);
        // Another app has its own minute.
        assert_eq!(desk.soon(&[], SEC), None);
        assert_eq!(desk.soon(&["figma"], SEC), Some(SceneId::Create));
    }

    #[test]
    fn a_switch_by_hand_during_the_minute_wins_as_ever() {
        let mut desk = Desk::new();
        desk.soon(&["code"], SEC);
        desk.soon(&[], MINUTE);
        desk.soon(&["code"], SEC);
        desk.hand(Some(SceneId::Chill));
        assert_eq!(desk.auto.wait(desk.clock), None);
        assert_eq!(desk.soon(&["code"], 10 * MINUTE), Some(SceneId::Chill));
        // Left by hand, not by itself: opened again, it is there at once.
        assert_eq!(desk.soon(&[], SEC), Some(SceneId::Chill));
        assert_eq!(desk.soon(&["code"], SEC), CODE);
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
