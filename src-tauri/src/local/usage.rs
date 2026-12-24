//! Which app was in front and for how long, for Screen time and for the
//! most used apps in Quick launcher. It is worked out from what the dock
//! already knows of the open apps.
//!
//! It is kept only while one of the two is on the desktop, in one file on
//! this PC (`usage.json`) and for two weeks. Without them the file is
//! deleted. Only an app's name and its minutes are kept, never a window's
//! title, and neither is ever logged.

use serde::{Deserialize, Serialize};

use super::kept::{self, Content, Kept};

const MINUTE: i64 = 60_000;
/// The time is kept in quarters of an hour: every time zone's hours and
/// days are made of whole ones.
pub const QUARTER: i64 = 15 * MINUTE;
/// This week and the last, and the day the first one began.
const KEEP: i64 = 15 * 24 * 60 * MINUTE;
/// While an app is in front its time is noted this often.
const NOTE: i64 = MINUTE;
/// Longer without a note, and the PC was asleep.
const ASLEEP: i64 = 3 * MINUTE;
/// Nobody touched the PC for this long: nobody is there.
const AWAY: i64 = 5 * MINUTE;
/// How often the file is written.
const SAVE: i64 = 2 * MINUTE;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    /// The dock's key for it.
    pub key: String,
    pub name: String,
}

/// The quarter's number since 1970, the app's place in the list, and how
/// long it was in front, in milliseconds.
pub type Slot = (i64, usize, i64);

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Used {
    pub apps: Vec<App>,
    /// The oldest first.
    #[serde(deserialize_with = "kept::each")]
    pub slots: Vec<Slot>,
}

#[derive(Debug, Default)]
struct Log {
    used: Used,
    /// The app in front, and up to when its time is counted.
    on: Option<(usize, i64)>,
    saved: i64,
}

impl Used {
    fn add(&mut self, app: usize, mut from: i64, to: i64) {
        while from < to {
            let at = from.div_euclid(QUARTER);
            let end = to.min((at + 1) * QUARTER);
            let had = self
                .slots
                .iter_mut()
                .rev()
                .take_while(|slot| slot.0 >= at)
                .find(|slot| slot.0 == at && slot.1 == app);
            match had {
                // Never more than there is, if the clock was set back.
                Some(slot) => slot.2 = (slot.2 + end - from).min(QUARTER),
                None => self.slots.push((at, app, end - from)),
            }
            from = end;
        }
    }

    /// Lets go of what is older than two weeks, and of the apps nobody used
    /// since; `on` is the one in front, which stays.
    fn trim(&mut self, now: i64, on: Option<usize>) -> Option<usize> {
        let before = self.slots.len();
        let first = (now - KEEP).div_euclid(QUARTER);
        self.slots.retain(|slot| slot.0 >= first);
        if self.slots.len() == before {
            return on;
        }
        let mut kept = Vec::new();
        let places: Vec<Option<usize>> = std::mem::take(&mut self.apps)
            .into_iter()
            .enumerate()
            .map(|(at, app)| {
                let used = on == Some(at) || self.slots.iter().any(|slot| slot.1 == at);
                used.then(|| {
                    kept.push(app);
                    kept.len() - 1
                })
            })
            .collect();
        self.apps = kept;
        let place = |at: usize| places.get(at).copied().flatten();
        self.slots.retain_mut(|slot| {
            place(slot.1).is_some_and(|at| {
                slot.1 = at;
                true
            })
        });
        on.and_then(place)
    }
}

impl Log {
    /// The app in front at `now`, by its key and name; `idle` after the
    /// last input, unless something fills the screen.
    fn look(&mut self, front: Option<(&str, &str)>, idle: i64, now: i64) {
        let away = idle >= AWAY;
        if let Some((app, noted)) = self.on
            && now - noted <= ASLEEP
            && !away
        {
            self.used.add(app, noted, now);
        }
        let app = front.map(|(key, name)| {
            let known = self.used.apps.iter().position(|app| app.key == key);
            known.unwrap_or_else(|| {
                self.used.apps.push(App {
                    key: key.to_owned(),
                    name: name.to_owned(),
                });
                self.used.apps.len() - 1
            })
        });
        self.on = self.used.trim(now, app).map(|app| (app, now));
    }

    /// Looks, and whether it is time to write the file.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn look_and_save(&mut self, front: Option<(&str, &str)>, idle: i64, now: i64) -> bool {
        self.look(front, idle, now);
        let due = (now - self.saved).abs() >= SAVE;
        if due {
            self.saved = now;
        }
        due
    }
}

impl Content for Log {
    const FILE: &'static str = "usage.json";

    fn read(bytes: &[u8]) -> Option<Self> {
        let mut used: Used = serde_json::from_slice(bytes).ok()?;
        let apps = used.apps.len();
        used.slots.retain(|slot| slot.1 < apps);
        Some(Self {
            used,
            ..Self::default()
        })
    }

    fn write(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&self.used)
    }
}

static LOG: Kept<Log> = Kept::new();

/// The last two weeks; the app in front up to the last note. Waits for a
/// file another program holds: not on the dock's thread.
pub fn read() -> Used {
    LOG.read(|log| log.used.clone()).unwrap_or_default()
}

/// Whether the widget has to say that the times can't be read.
pub fn unread() -> bool {
    LOG.unread()
}

/// Whether an app with this key was in front.
#[cfg(windows)]
pub fn knows(key: &str) -> bool {
    LOG.with(|log| log.used.apps.iter().any(|app| app.key == key))
        .unwrap_or(false)
}

#[cfg(windows)]
pub use watch::{apps_changed, wanted};

#[cfg(windows)]
mod watch {
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use tracing::warn;

    use super::super::{activity, ring};
    use super::{AWAY, LOG, NOTE};

    static THREAD: Mutex<Option<Sender<()>>> = Mutex::new(None);

    /// Whether Screen time or Quick launcher is on the desktop. Called for
    /// every change of the widgets.
    pub fn wanted(yes: bool) {
        let before = LOG.want(yes, || {});
        let mut thread = THREAD.lock().unwrap_or_else(PoisonError::into_inner);
        if !yes {
            // Its thread ends with the sender.
            *thread = None;
        } else if !before || thread.is_none() {
            let (sender, asked) = mpsc::channel();
            let _ = sender.send(());
            let started = std::thread::Builder::new()
                .name("usage".into())
                .spawn(move || watch(&asked));
            match started {
                Ok(_) => *thread = Some(sender),
                Err(err) => warn!(%err, "usage: no thread, no times"),
            }
        }
    }

    /// The dock's list of apps changed.
    pub fn apps_changed() {
        let thread = THREAD.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(thread) = thread.as_ref() {
            let _ = thread.send(());
        }
    }

    fn front() -> Option<(String, String)> {
        crate::ipc::APPS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|app| app.active)
            .map(|app| (app.key.clone(), app.name.clone()))
    }

    /// Sleeps until another app comes to the front, and wakes once a minute
    /// while one is.
    fn watch(asked: &Receiver<()>) {
        let note = Duration::from_millis(NOTE.unsigned_abs());
        let mut before: Option<(String, String)> = None;
        loop {
            let news = if before.is_some() {
                asked.recv_timeout(note)
            } else {
                asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            if news == Err(RecvTimeoutError::Disconnected) {
                return;
            }
            // A window's title may change many times a second.
            while asked.try_recv().is_ok() {}
            let front = front();
            if news.is_ok() && front == before {
                // Not a minute's note: those would never come while titles
                // change, so the time since the last one decides.
                let noted = LOG.with(|log| log.on).flatten();
                if noted.is_none_or(|(_, at)| ring::now() - at < NOTE) {
                    continue;
                }
            }
            let idle = activity::idle();
            let idle = if idle >= AWAY && activity::full_screen() {
                0
            } else {
                idle
            };
            let now = ring::now();
            let app = front
                .as_ref()
                .map(|(key, name)| (key.as_str(), name.as_str()));
            LOG.note(|log| log.look_and_save(app, idle, now));
            before = front;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::kept::testing;
    use super::*;

    const START: i64 = 1_000 * QUARTER;
    const FIGMA: Option<(&str, &str)> = Some(("path:figma", "Figma"));
    const CHROME: Option<(&str, &str)> = Some(("aumid:chrome", "Chrome"));

    /// Looks once a minute, as the thread does.
    fn minutes(log: &mut Log, front: Option<(&str, &str)>, from: i64, count: i64) {
        for minute in 0..=count {
            log.look(front, 0, START + (from + minute) * MINUTE);
        }
    }

    #[test]
    fn an_unknown_value_costs_only_itself() {
        let text = br#"{"apps": [{"key": "a", "name": "A"}], "slots": [[1000, 0, 60000], [1001, "a", 5]]}"#;
        let log: Log = Content::read(text).unwrap_or_default();
        assert_eq!(log.used.slots, [(1_000, 0, 60_000)]);
    }

    #[test]
    fn time_in_front_goes_to_its_quarter() {
        let mut log = Log::default();
        minutes(&mut log, FIGMA, 10, 10);
        minutes(&mut log, CHROME, 20, 2);
        minutes(&mut log, FIGMA, 22, 1);
        assert_eq!(
            log.used.slots,
            [
                (1_000, 0, 5 * MINUTE),
                (1_001, 0, 6 * MINUTE),
                (1_001, 1, 2 * MINUTE)
            ]
        );
    }

    #[test]
    fn nobody_there_and_sleep_are_not_counted() {
        let mut log = Log::default();
        log.look(FIGMA, 0, START);
        log.look(FIGMA, AWAY, START + MINUTE);
        assert_eq!(log.used.slots, []);
        // Back again: from the last look on.
        log.look(FIGMA, 0, START + 2 * MINUTE);
        assert_eq!(log.used.slots, [(1_000, 0, MINUTE)]);
        // The PC slept for an hour.
        log.look(FIGMA, 0, START + 62 * MINUTE);
        assert_eq!(log.used.slots.len(), 1);
    }

    #[test]
    fn a_clock_set_back_adds_nothing_twice() {
        let mut log = Log::default();
        minutes(&mut log, FIGMA, 0, 14);
        log.look(FIGMA, 0, START);
        minutes(&mut log, FIGMA, 0, 14);
        assert_eq!(log.used.slots, [(1_000, 0, QUARTER)]);
    }

    #[test]
    fn two_weeks_are_kept_and_unused_apps_let_go() {
        let mut log = Log::default();
        minutes(&mut log, FIGMA, 0, 1);
        minutes(&mut log, CHROME, 1, 1);
        let later = START + KEEP + QUARTER;
        log.look(CHROME, 0, later);
        assert_eq!(log.used.slots, []);
        assert_eq!(log.used.apps.len(), 1);
        log.look(CHROME, 0, later + MINUTE);
        assert_eq!(log.used.apps[log.used.slots[0].1].name, "Chrome");
    }

    #[test]
    fn held_or_damaged_times_are_never_written_over() {
        let used = Used {
            apps: vec![App {
                key: "path:figma".into(),
                name: "Figma".into(),
            }],
            slots: vec![(1_000, 0, MINUTE)],
        };
        let bytes = serde_json::to_vec(&used).unwrap_or_default();
        testing::held_and_damaged::<Log>(&bytes, |log| {
            for minute in 0..5 {
                log.note(|log| log.look_and_save(CHROME, 0, START + minute * MINUTE));
            }
        });
    }
}
