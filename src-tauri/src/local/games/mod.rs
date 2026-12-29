//! The games on this PC, what is played and for how long, and what is being
//! downloaded: Game library, Session timer and Download queue.
//!
//! Which games there are comes from what Steam, Epic Games, GOG and Windows
//! itself keep on this PC; no store is asked and nothing is written there.
//! That a game runs comes from the dock's own list of open apps, so nothing
//! polls for it.
//!
//! The times played are kept only while a Game library or Session timer is
//! on the desktop, in one file on this PC (`games.json`). Without them the
//! file is deleted.

mod epic;
#[cfg(windows)]
mod found;
mod steam;
mod vdf;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::kept::{self, Content, Kept};

#[cfg(windows)]
pub use found::{apps_changed, art, installs, is_game, open_store, read, start, wanted};

const MINUTE: i64 = 60_000;
/// Shorter than this was not a session: a start that failed, or a look.
const SHORT: i64 = MINUTE;
/// A game closed and open again within this goes on with its session.
const JOIN: i64 = 5 * MINUTE;
/// While a game runs its time is noted this often.
const NOTE: i64 = MINUTE;
/// Longer without a note, and the PC was asleep.
const ASLEEP: i64 = 3 * MINUTE;
/// How long sessions are kept: a week and the day it began.
const KEEP: i64 = 8 * 24 * 60 * MINUTE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    Steam,
    Epic,
    Gog,
    Xbox,
    /// Any other game Windows knows.
    Other,
}

/// How a game is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// Its store's own link.
    Link(String),
    /// Its program, or the Start menu's entry for it.
    Program(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub store: Store,
    /// The folder it is in.
    pub dir: Option<PathBuf>,
    pub start: Start,
    /// When it was last played as its store or Windows knows it, in
    /// milliseconds since 1970.
    pub played: Option<i64>,
    pub installing: bool,
    /// A picture on disk, and the program whose icon stands in for one.
    pub picture: Option<PathBuf>,
    pub icon: Option<PathBuf>,
}

/// A game or update on its way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub id: String,
    pub name: String,
    pub store: Store,
    /// Not installed before.
    pub fresh: bool,
    pub runs: bool,
    pub paused: bool,
    /// Bytes; `wanted` is 0 while the store doesn't say.
    pub had: u64,
    pub wanted: u64,
    /// Bytes a second.
    pub speed: Option<u64>,
}

/// A game played from one time to another, in milliseconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub from: i64,
    pub to: i64,
}

/// What the file holds.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Log {
    /// The oldest first.
    #[serde(deserialize_with = "kept::each")]
    sessions: Vec<Session>,
    /// When each game was last played here.
    #[serde(deserialize_with = "kept::each_named")]
    last: HashMap<String, i64>,
    /// The game that runs; its session is the last one.
    #[serde(skip)]
    on: Option<String>,
}

impl Log {
    /// A last time after `now` was noted while the clock was ahead. It
    /// becomes `now`, once, so what is played next comes before it (KD-264).
    /// One of a store's is noted here, as its own list isn't ours to change.
    /// True for something to save.
    fn settle(&mut self, games: &[Game], now: i64) -> bool {
        let mut changed = false;
        for at in self.last.values_mut().filter(|at| **at > now) {
            *at = now;
            changed = true;
        }
        for game in games.iter().filter(|game| game.played > Some(now)) {
            if !self.last.contains_key(&game.id) {
                self.last.insert(game.id.clone(), now);
                changed = true;
            }
        }
        changed
    }

    /// The game that runs at `now`, by id and name. True for something to
    /// save.
    fn look(&mut self, game: Option<(&str, &str)>, now: i64) -> bool {
        // The clock was set back: what is after it never was.
        self.sessions.retain(|one| one.from <= now);
        let before = self.sessions.len();
        self.sessions.retain(|one| one.to > now - KEEP);
        let mut changed = self.sessions.len() != before;
        let on = self.on.take();
        let open = self
            .sessions
            .last_mut()
            .filter(|one| on.as_deref() == Some(one.id.as_str()));
        if let Some(open) = open {
            let awake = now - open.to < ASLEEP;
            if awake {
                open.to = now;
                changed = true;
            }
            self.last.insert(open.id.clone(), open.to);
            if awake && game.is_some_and(|(id, _)| id == open.id) {
                self.on = on;
                return true;
            }
            if open.to - open.from < SHORT {
                self.sessions.pop();
            }
        }
        let Some((id, name)) = game else {
            return changed;
        };
        let goes_on = self
            .sessions
            .last_mut()
            .filter(|one| one.id == id && now - one.to < JOIN);
        if let Some(one) = goes_on {
            one.to = now;
        } else {
            self.sessions.push(Session {
                id: id.to_owned(),
                name: name.to_owned(),
                from: now,
                to: now,
            });
        }
        self.last.insert(id.to_owned(), now);
        self.on = Some(id.to_owned());
        true
    }
}

/// An open app: the dock's key for it, its name, and whether it is in front.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    key: String,
    name: String,
    active: bool,
}

/// Whether `game` is this app: its program is in the game's folder or, for
/// an app without a path, it has the game's name.
fn is(game: &Game, app: &Open) -> bool {
    let Some(path) = app.key.strip_prefix("path:") else {
        return app.name.eq_ignore_ascii_case(&game.name);
    };
    game.dir.as_deref().is_some_and(|dir| inside(path, dir))
}

/// Windows' paths don't mind upper and lower case.
fn inside(path: &str, dir: &Path) -> bool {
    let dir = dir.to_string_lossy().to_lowercase().replace('/', "\\");
    let dir = dir.trim_end_matches('\\');
    !dir.is_empty()
        && path
            .to_lowercase()
            .replace('/', "\\")
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('\\'))
}

/// The game that runs: the one that already did, else the one in front,
/// else any.
fn running<'a>(games: &'a [Game], open: &[Open], before: Option<&str>) -> Option<&'a Game> {
    let on: Vec<(&Game, bool)> = open
        .iter()
        .filter_map(|app| {
            let game = games
                .iter()
                .find(|game| !game.installing && is(game, app))?;
            Some((game, app.active))
        })
        .collect();
    on.iter()
        .find(|(game, _)| before == Some(game.id.as_str()))
        .or_else(|| on.iter().find(|(_, active)| *active))
        .or_else(|| on.first())
        .map(|(game, _)| *game)
}

/// The games as the widgets show them: the last played first, then those
/// on their way, then the rest by name.
fn sorted(mut games: Vec<Game>, last: &HashMap<String, i64>, now: i64) -> Vec<Game> {
    for game in &mut games {
        let here = last.get(&game.id).copied();
        // A date to come says nothing beside one of our own.
        let theirs = game.played.filter(|at| *at <= now || here.is_none());
        game.played = theirs.max(here).map(|at| at.min(now));
    }
    games.sort_by(|a, b| {
        b.played
            .cmp(&a.played)
            .then(b.installing.cmp(&a.installing))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    games
}

/// What waits, in the order it will come: what runs first.
fn queued(mut installs: Vec<Install>) -> Vec<Install> {
    installs.sort_by(|a, b| {
        b.runs
            .cmp(&a.runs)
            .then((b.had > 0).cmp(&(a.had > 0)))
            .then(a.paused.cmp(&b.paused))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    installs
}

impl Content for Log {
    const FILE: &'static str = "games.json";

    fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }

    fn write(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(self)
    }
}

static LOG: Kept<Log> = Kept::new();

/// Whether the widgets have to say that the times can't be read.
pub fn unread() -> bool {
    LOG.unread()
}

#[cfg(test)]
mod tests {
    use super::super::kept::testing;
    use super::*;

    const HOUR: i64 = 60 * MINUTE;

    fn game(id: &str, name: &str, dir: &str) -> Game {
        Game {
            id: id.into(),
            name: name.into(),
            store: Store::Steam,
            dir: Some(dir.into()),
            start: Start::Link(String::new()),
            played: None,
            installing: false,
            picture: None,
            icon: None,
        }
    }

    fn open(key: &str, name: &str, active: bool) -> Open {
        Open {
            key: key.into(),
            name: name.into(),
            active,
        }
    }

    /// Notes the game every minute from `from` to `to`.
    fn play(log: &mut Log, id: &str, from: i64, to: i64) {
        for minute in from / MINUTE..=to / MINUTE {
            log.look(Some((id, id)), minute * MINUTE);
        }
    }

    fn spans(log: &Log) -> Vec<(&str, i64, i64)> {
        log.sessions
            .iter()
            .map(|one| (one.id.as_str(), one.from / MINUTE, one.to / MINUTE))
            .collect()
    }

    #[test]
    fn an_unknown_value_costs_only_itself() {
        let text = br#"{"sessions": [
            {"id": "a", "name": "A", "from": 1, "to": 2},
            {"id": "b"}
        ], "last": {"a": 2, "b": "yesterday"}}"#;
        let log: Log = Content::read(text).unwrap_or_default();
        assert_eq!(log.sessions.len(), 1);
        assert_eq!(log.last, HashMap::from([("a".to_owned(), 2)]));
    }

    #[test]
    fn a_session_runs_from_start_to_close() {
        let mut log = Log::default();
        play(&mut log, "a", HOUR, 2 * HOUR);
        assert_eq!(log.on.as_deref(), Some("a"));
        assert!(log.look(None, 2 * HOUR + 30_000));
        assert_eq!(log.on, None);
        assert_eq!(spans(&log), [("a", 60, 120)]);
        assert_eq!(log.last.get("a"), Some(&(2 * HOUR + 30_000)));
        // Nothing more to say.
        assert!(!log.look(None, 3 * HOUR));
    }

    #[test]
    fn a_quick_restart_goes_on_and_a_later_one_is_new() {
        let mut log = Log::default();
        play(&mut log, "a", 0, HOUR);
        log.look(None, HOUR);
        play(&mut log, "a", HOUR + 3 * MINUTE, 2 * HOUR);
        assert_eq!(spans(&log), [("a", 0, 120)]);
        log.look(None, 2 * HOUR);
        play(&mut log, "a", 3 * HOUR, 4 * HOUR);
        assert_eq!(spans(&log), [("a", 0, 120), ("a", 180, 240)]);
        // Kaleo Dock itself restarted: the file knows no game that runs.
        let mut read = Log {
            on: None,
            ..log.clone()
        };
        read.look(Some(("a", "a")), 4 * HOUR + MINUTE);
        assert_eq!(read.sessions.len(), 2);
    }

    #[test]
    fn sleep_is_not_play_and_a_look_is_no_session() {
        let mut log = Log::default();
        play(&mut log, "a", 0, HOUR);
        play(&mut log, "a", 9 * HOUR, 10 * HOUR);
        assert_eq!(spans(&log), [("a", 0, 60), ("a", 540, 600)]);
        log.look(None, 10 * HOUR);
        log.look(Some(("b", "b")), 11 * HOUR);
        log.look(None, 11 * HOUR + 20_000);
        assert_eq!(log.sessions.len(), 2);
        // Still the last one played.
        assert_eq!(log.last.get("b"), Some(&(11 * HOUR + 20_000)));
    }

    #[test]
    fn another_game_starts_its_own_and_a_week_is_kept() {
        let mut log = Log::default();
        play(&mut log, "a", 0, HOUR);
        play(&mut log, "b", HOUR, 2 * HOUR);
        assert_eq!(spans(&log), [("a", 0, 60), ("b", 60, 120)]);
        log.look(None, 2 * HOUR);
        assert!(log.look(None, KEEP + HOUR + 1));
        assert_eq!(spans(&log), [("b", 60, 120)]);
        assert_eq!(log.last.len(), 2);
        // The clock set back an hour before it.
        log.look(None, 0);
        assert!(log.sessions.is_empty());
    }

    #[test]
    fn a_game_is_known_by_its_folder_or_its_name() {
        let drift = game("a", "Skyward Drift", "C:\\Steam\\common\\Skyward Drift");
        let key = "path:c:\\steam\\common\\skyward drift\\bin\\drift.exe";
        assert!(is(&drift, &open(key, "x", false)));
        let other = "path:c:\\steam\\common\\skyward drift 2\\drift.exe";
        assert!(!is(&drift, &open(other, "Skyward Drift", false)));
        assert!(is(
            &drift,
            &open("aumid:studio.drift!app", "SKYWARD DRIFT", false)
        ));
        let nowhere = Game { dir: None, ..drift };
        assert!(!is(&nowhere, &open(key, "x", false)));
        assert!(!inside("c:\\a.exe", Path::new("")));
    }

    #[test]
    fn the_game_that_ran_goes_before_the_one_in_front() {
        let games = [
            game("a", "A", "C:\\a"),
            game("b", "B", "C:\\b"),
            Game {
                installing: true,
                ..game("c", "C", "C:\\c")
            },
        ];
        let apps = [
            open("path:c:\\a\\a.exe", "A", false),
            open("path:c:\\b\\b.exe", "B", true),
            open("path:c:\\c\\c.exe", "C", true),
        ];
        let id = |apps: &[Open], before| running(&games, apps, before).map(|game| game.id.clone());
        assert_eq!(id(&apps, None).as_deref(), Some("b"));
        assert_eq!(id(&apps, Some("a")).as_deref(), Some("a"));
        assert_eq!(id(&apps[..1], Some("b")).as_deref(), Some("a"));
        assert_eq!(id(&apps[2..], None), None);
    }

    #[test]
    fn the_last_played_comes_first() {
        let mut new = game("new", "Ember Run", "");
        new.installing = true;
        let mut old = game("old", "Hollow Tide", "");
        old.played = Some(5);
        let games = vec![game("z", "Zinc", ""), new, old, game("a", "Arc", "")];
        let last = HashMap::from([("a".to_owned(), 9)]);
        let ids: Vec<_> = sorted(games, &last, 10)
            .into_iter()
            .map(|game| game.id)
            .collect();
        assert_eq!(ids, ["a", "old", "new", "z"]);
    }

    /// KD-264: played while the clock was a year ahead, it stayed on top and
    /// "Today" for that year.
    #[test]
    fn a_time_to_come_counts_as_now_until_another_game_is_played() {
        const YEAR: i64 = 365 * 24 * HOUR;
        let now = 100 * HOUR;
        let mut steams = game("steam", "Hollow Tide", "");
        steams.played = Some(now + YEAR);
        let games = [
            steams,
            game("ours", "Ember Run", ""),
            game("next", "Arc", ""),
        ];
        let mut log = Log::default();
        log.last.insert("ours".to_owned(), now + YEAR);
        let shown = |log: &Log, now| -> Vec<(String, Option<i64>)> {
            sorted(games.to_vec(), &log.last, now)
                .into_iter()
                .map(|game| (game.id, game.played))
                .collect()
        };
        let one = |id: &str, played| (id.to_owned(), played);
        // Before anything is noted, too.
        let first = [
            one("ours", Some(now)),
            one("steam", Some(now)),
            one("next", None),
        ];
        assert_eq!(shown(&log, now), first);
        assert!(log.settle(&games, now));
        assert!(!log.settle(&games, now + MINUTE));
        play(&mut log, "next", now + HOUR, now + 2 * HOUR);
        assert_eq!(
            shown(&log, now + 3 * HOUR)
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            ["next", "ours", "steam"]
        );
        assert_eq!(shown(&log, now + 3 * HOUR)[1], one("ours", Some(now)));
    }

    #[test]
    fn held_or_damaged_times_are_never_written_over() {
        let mut old = Log::default();
        play(&mut old, "a", HOUR, 2 * HOUR);
        let bytes = serde_json::to_vec(&old).unwrap_or_default();
        testing::held_and_damaged::<Log>(&bytes, |log| {
            log.note(|log| log.look(Some(("b", "b")), 3 * HOUR));
            log.note(|log| log.look(None, 3 * HOUR + 2 * MINUTE));
        });
    }
}
