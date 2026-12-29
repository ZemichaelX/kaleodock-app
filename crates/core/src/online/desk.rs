//! The last reading of each kind. Every widget that shows the same thing
//! shares one reading, so three GitHub widgets ask no more than one, and a
//! reading that couldn't be renewed stays, with how old it is.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::answer::Outcome;
use super::poll::{Health, Timetable};

/// How long a widget waits for a reading another one asked for.
const WAIT: Duration = Duration::from_secs(25);

/// A reading as a widget gets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading<V> {
    /// The last one that came through, however old.
    pub value: Option<V>,
    /// When it came, ms since 1970; 0 never.
    pub updated_ms: i64,
    pub health: Health,
    /// Asking again before this gives the same.
    pub next_ms: i64,
}

/// What asking the service gave.
pub struct Got<V> {
    pub outcome: Outcome,
    pub value: Option<V>,
    /// How often to ask from now on, when that depends on the answer.
    pub every_ms: Option<i64>,
    /// With [`Outcome::Old`]: when the value was made, on the PC's clock.
    pub made_ms: Option<i64>,
}

impl<V> Got<V> {
    /// Data the service answers with though it was made long ago.
    #[must_use]
    pub fn old(value: V, made_ms: i64) -> Self {
        Self {
            outcome: Outcome::Old,
            value: Some(value),
            every_ms: None,
            made_ms: Some(made_ms),
        }
    }

    #[must_use]
    pub fn none(outcome: Outcome) -> Self {
        Self {
            outcome,
            value: None,
            every_ms: None,
            made_ms: None,
        }
    }

    #[must_use]
    pub fn fresh(value: V) -> Self {
        Self {
            outcome: Outcome::Fresh,
            value: Some(value),
            every_ms: None,
            made_ms: None,
        }
    }
}

struct Entry<V> {
    value: Option<V>,
    updated_ms: i64,
    table: Timetable,
    asking: bool,
    used_ms: i64,
}

type Entries<K, V> = Option<HashMap<K, Entry<V>>>;

pub struct Desk<K, V> {
    /// With how many times it was cleared.
    entries: Mutex<(u64, Entries<K, V>)>,
    done: Condvar,
    most: usize,
}

impl<K: Eq + Hash + Clone, V: Clone> Desk<K, V> {
    /// Keeps the `most` readings used last.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            entries: Mutex::new((0, None)),
            done: Condvar::new(),
            most,
        }
    }

    fn lock(&self) -> MutexGuard<'_, (u64, Entries<K, V>)> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The reading for `key`: the one there is while it is fresh, else
    /// what `ask` gives. `ask` runs without the lock, and once however
    /// many widgets want it; `now` is read again after it.
    pub fn read(
        &self,
        key: &K,
        every_ms: i64,
        now: &dyn Fn() -> i64,
        ask: impl FnOnce(Option<&V>) -> Got<V>,
    ) -> Reading<V> {
        let (cleared, last) = {
            let mut entries = self.lock();
            let at = now();
            let cleared = entries.0;
            let entry = entries
                .1
                .get_or_insert_default()
                .entry(key.clone())
                .or_insert_with(|| Entry {
                    value: None,
                    updated_ms: 0,
                    table: Timetable::new(every_ms),
                    asking: false,
                    used_ms: at,
                });
            entry.used_ms = at;
            if entry.asking {
                return self.wait(entries, key);
            }
            if !entry.table.due(at) {
                return reading(entry);
            }
            entry.asking = true;
            (cleared, entry.value.clone())
        };
        let got = ask(last.as_ref());
        let mut entries = self.lock();
        // Cleared meanwhile: this answer is another account's, and the
        // entry, if there is one, belongs to whoever asked since.
        if entries.0 != cleared {
            return missing();
        }
        let at = now();
        let read = entries
            .1
            .as_mut()
            .and_then(|all| all.get_mut(key))
            .map_or_else(missing, |entry| {
                entry.asking = false;
                if let Some(every) = got.every_ms {
                    entry.table.pace(every);
                }
                entry.table.note(got.outcome, at);
                // An old answer doesn't push out one that was made since.
                let made = got.made_ms.unwrap_or(at);
                let newer =
                    entry.value.is_none() || got.made_ms.is_none() || made > entry.updated_ms;
                if let Some(value) = got.value.filter(|_| newer) {
                    entry.value = Some(value);
                    entry.updated_ms = made;
                }
                if entry.table.health() == Health::Good {
                    entry.updated_ms = at;
                }
                reading(entry)
            });
        if let Some(all) = entries.1.as_mut() {
            forget_oldest(all, self.most);
        }
        drop(entries);
        self.done.notify_all();
        read
    }

    fn wait(&self, entries: MutexGuard<'_, (u64, Entries<K, V>)>, key: &K) -> Reading<V> {
        let asking = |all: &mut (u64, Entries<K, V>)| {
            all.1
                .as_ref()
                .and_then(|all| all.get(key))
                .is_some_and(|entry| entry.asking)
        };
        let (entries, _) = self
            .done
            .wait_timeout_while(entries, WAIT, asking)
            .unwrap_or_else(PoisonError::into_inner);
        entries
            .1
            .as_ref()
            .and_then(|all| all.get(key))
            .map_or_else(missing, reading)
    }

    /// Forgets every reading: another account's must never show.
    pub fn clear(&self) {
        let mut entries = self.lock();
        *entries = (entries.0 + 1, None);
        drop(entries);
        self.done.notify_all();
    }

    /// The network came back: those that missed it may ask now.
    pub fn back_online(&self) {
        for entry in self.lock().1.iter_mut().flat_map(HashMap::values_mut) {
            entry.table.back_online();
        }
    }
}

fn reading<V: Clone>(entry: &Entry<V>) -> Reading<V> {
    Reading {
        value: entry.value.clone(),
        updated_ms: entry.updated_ms,
        health: entry.table.health(),
        next_ms: entry.table.next_ms(),
    }
}

/// Cleared while it was being read.
fn missing<V>() -> Reading<V> {
    Reading {
        value: None,
        updated_ms: 0,
        health: Health::Waiting,
        next_ms: 0,
    }
}

fn forget_oldest<K: Eq + Hash + Clone, V>(all: &mut HashMap<K, Entry<V>>, most: usize) {
    while all.len() > most {
        let oldest = all
            .iter()
            .filter(|(_, entry)| !entry.asking)
            .min_by_key(|(_, entry)| entry.used_ms)
            .map(|(key, _)| key.clone());
        let Some(oldest) = oldest else { return };
        all.remove(&oldest);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    const EVERY: i64 = 60_000;

    #[test]
    fn asks_once_until_it_is_due() {
        let desk = Desk::new(4);
        let clock = Cell::new(1000);
        let now = || clock.get();
        let first = desk.read(&"a", EVERY, &now, |_| Got::fresh(1));
        assert_eq!((first.value, first.health), (Some(1), Health::Good));
        let same = desk.read(&"a", EVERY, &now, |_| Got::fresh(2));
        assert_eq!(same, first);
        clock.set(1000 + EVERY);
        let next = desk.read(&"a", EVERY, &now, |last| {
            assert_eq!(last, Some(&1));
            Got::fresh(2)
        });
        assert_eq!((next.value, next.updated_ms), (Some(2), 1000 + EVERY));
    }

    #[test]
    fn the_last_reading_stays_while_offline_with_its_age() {
        let desk = Desk::new(4);
        let clock = Cell::new(0);
        let now = || clock.get();
        desk.read(&"a", EVERY, &now, |_| Got::fresh(1));
        clock.set(EVERY);
        let offline = desk.read(&"a", EVERY, &now, |_| Got::none(Outcome::Offline));
        assert_eq!(
            offline,
            Reading {
                value: Some(1),
                updated_ms: 0,
                health: Health::Offline,
                next_ms: 2 * EVERY
            }
        );
        desk.back_online();
        let back = desk.read(&"a", EVERY, &now, |_| Got::none(Outcome::Same));
        assert_eq!((back.value, back.updated_ms), (Some(1), EVERY));
    }

    #[test]
    fn old_data_keeps_its_own_age_and_never_replaces_newer() {
        let desk = Desk::new(4);
        let clock = Cell::new(10 * EVERY);
        let now = || clock.get();
        let old = |made| {
            clock.set(clock.get() + EVERY);
            let read = desk.read(&"a", EVERY, &now, |_| Got::old(made, made));
            assert_eq!(
                (read.health, read.next_ms),
                (Health::Old, clock.get() + EVERY)
            );
            (read.value, read.updated_ms)
        };
        assert_eq!(old(5), (Some(5), 5));
        assert_eq!(old(4), (Some(5), 5));
        assert_eq!(old(6), (Some(6), 6));
    }

    #[test]
    fn a_build_that_runs_is_asked_about_more_often() {
        let desk = Desk::new(4);
        let now = || 0;
        let read = desk.read(&"a", EVERY, &now, |_| Got {
            every_ms: Some(EVERY / 2),
            ..Got::fresh(1)
        });
        assert_eq!(read.next_ms, EVERY / 2);
    }

    #[test]
    fn widgets_that_want_the_same_share_one_question() {
        let desk = Desk::new(4);
        let asked = AtomicU32::new(0);
        let together = Barrier::new(3);
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    together.wait();
                    let read = desk.read(&"a", EVERY, &|| 0, |_| {
                        asked.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(30));
                        Got::fresh(7)
                    });
                    assert_eq!(read.value, Some(7));
                });
            }
        });
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn signing_out_while_reading_keeps_nothing() {
        let desk = Desk::new(4);
        let read = desk.read(&"a", EVERY, &|| 0, |_| {
            desk.clear();
            Got::fresh(1)
        });
        assert_eq!(read, missing());
    }

    #[test]
    fn an_answer_for_the_account_before_never_reaches_the_next_one() {
        let desk = Desk::new(4);
        let late = desk.read(&"a", EVERY, &|| 0, |_| {
            desk.clear();
            // Signed in as someone else, and read again, before it came.
            let new = desk.read(&"a", EVERY, &|| 0, |_| Got::fresh("new"));
            assert_eq!(new.value, Some("new"));
            Got::fresh("old")
        });
        assert_eq!(late.value, None);
        let read = desk.read(&"a", EVERY, &|| 0, |_| Got::fresh("later"));
        assert_eq!(read.value, Some("new"));
    }

    #[test]
    fn keeps_only_the_ones_used_last() {
        let desk = Desk::new(2);
        let clock = Cell::new(0);
        let now = || clock.get();
        for (at, key) in ["a", "b", "c"].into_iter().enumerate() {
            clock.set(i64::try_from(at).unwrap_or(0));
            desk.read(&key, EVERY, &now, |_| Got::fresh(at));
        }
        let again = desk.read(&"a", EVERY, &now, |last| {
            assert_eq!(last, None);
            Got::fresh(9)
        });
        assert_eq!(again.value, Some(9));
    }
}
