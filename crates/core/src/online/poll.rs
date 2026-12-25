//! When a widget may ask its service again. Gentle by design: a steady
//! pace while all is well, longer and longer waits while it isn't, never
//! sooner than the service said, and nothing at all once signed out.

use super::answer::Outcome;

const MINUTE: i64 = 60_000;
/// The first wait after a miss, doubled with each miss in a row.
const FIRST_WAIT: i64 = MINUTE;
/// The longest a widget waits on its own account.
const LONGEST_WAIT: i64 = 60 * MINUTE;
/// The longest a service can put a widget off, in case of a wild header.
const LONGEST_ASKED: i64 = 24 * 60 * MINUTE;
/// So many unreadable answers in a row are a service that has changed. A
/// fault of theirs can look the same once or twice.
const CHANGED: u32 = 3;

/// Whether it is still before `next_ms`, which was set at `set_ms`. Both are
/// the PC's clock: one that ran ahead and was put right would otherwise
/// keep a widget waiting for a time that is hours or years away.
#[must_use]
pub fn early(now_ms: i64, set_ms: i64, next_ms: i64) -> bool {
    now_ms < next_ms && now_ms > set_ms - MINUTE
}

/// How a reading stands, for the widget to say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Health {
    /// Not asked yet.
    #[default]
    Waiting,
    Good,
    Offline,
    Limited,
    Refused,
    /// Answer after answer, it sent data in a form this version doesn't
    /// know: the service has changed.
    Changed,
    /// It answers with data that was made long ago.
    Old,
    /// It isn't there, or this account may not see it.
    Missing,
    SignedOut,
}

/// One reading's timetable.
#[derive(Debug, Clone)]
pub struct Timetable {
    every_ms: i64,
    next_ms: i64,
    /// When `next_ms` was set.
    set_ms: i64,
    misses: u32,
    /// Answers in a row that didn't read.
    unread: u32,
    health: Health,
}

impl Timetable {
    /// Asks every `every_ms` while all is well.
    #[must_use]
    pub fn new(every_ms: i64) -> Self {
        Self {
            every_ms: every_ms.max(MINUTE / 2),
            next_ms: 0,
            set_ms: 0,
            misses: 0,
            unread: 0,
            health: Health::Waiting,
        }
    }

    /// Whether the widget may ask now.
    #[must_use]
    pub fn due(&self, now_ms: i64) -> bool {
        self.health != Health::SignedOut && !early(now_ms, self.set_ms, self.next_ms)
    }

    /// When it may ask next, ms since 1970.
    #[must_use]
    pub fn next_ms(&self) -> i64 {
        self.next_ms
    }

    #[must_use]
    pub fn health(&self) -> Health {
        self.health
    }

    /// Changes the steady pace, from now on: a build that runs is asked
    /// about more often than one that is done.
    pub fn pace(&mut self, every_ms: i64) {
        self.every_ms = every_ms.max(MINUTE / 2);
    }

    /// Notes how a request ended and works out the next one.
    pub fn note(&mut self, outcome: Outcome, now_ms: i64) {
        match outcome {
            Outcome::Unreadable => self.unread = self.unread.saturating_add(1),
            // Says nothing about the form of its answers.
            Outcome::Offline | Outcome::Limited(_) => {}
            _ => self.unread = 0,
        }
        let (health, wait) = match outcome {
            Outcome::Fresh | Outcome::Same => {
                self.misses = 0;
                (Health::Good, self.every_ms)
            }
            Outcome::Old => {
                self.misses = 0;
                (Health::Old, self.every_ms)
            }
            Outcome::Unreadable if self.unread >= CHANGED => (Health::Changed, self.back_off()),
            Outcome::SignedOut => (Health::SignedOut, 0),
            Outcome::Offline => (Health::Offline, self.back_off()),
            Outcome::Refused | Outcome::Unreadable => (Health::Refused, self.back_off()),
            Outcome::Missing => (Health::Missing, self.back_off()),
            Outcome::Limited(again) => {
                let asked = again.map_or(0, |at| (at - now_ms).clamp(0, LONGEST_ASKED));
                (Health::Limited, self.back_off().max(asked))
            }
        };
        self.health = health;
        self.set_ms = now_ms;
        self.next_ms = now_ms + wait;
    }

    fn back_off(&mut self) -> i64 {
        let doubled = FIRST_WAIT << self.misses.min(6);
        self.misses += 1;
        doubled
            .min(LONGEST_WAIT)
            .max(self.every_ms.min(LONGEST_WAIT) / 4)
    }

    /// Starts over, as after signing in again.
    pub fn reset(&mut self) {
        self.next_ms = 0;
        self.misses = 0;
        self.unread = 0;
        self.health = Health::Waiting;
    }

    /// The network came back: whatever waited only because it was away
    /// may ask now. A service's own limit still holds.
    pub fn back_online(&mut self) {
        if self.health == Health::Offline {
            self.next_ms = 0;
            self.misses = 0;
        }
    }

    /// What was read no longer fits (the PC is in another time zone): it is
    /// read again now. One that waits after a failure waits on.
    pub fn read_again(&mut self) {
        if self.health == Health::Good {
            self.next_ms = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_steady_pace_while_all_is_well() {
        let mut table = Timetable::new(5 * MINUTE);
        assert!(table.due(0));
        table.note(Outcome::Fresh, 1000);
        assert_eq!(table.next_ms(), 1000 + 5 * MINUTE);
        assert!(!table.due(1000 + 5 * MINUTE - 1));
        assert!(table.due(1000 + 5 * MINUTE));
        assert_eq!(table.health(), Health::Good);
    }

    #[test]
    fn waits_longer_with_each_miss_up_to_an_hour_then_recovers() {
        let mut table = Timetable::new(MINUTE);
        let mut waits = Vec::new();
        for _ in 0..8 {
            table.note(Outcome::Offline, 0);
            waits.push(table.next_ms() / MINUTE);
        }
        assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60]);
        table.note(Outcome::Same, 0);
        assert_eq!(table.next_ms(), MINUTE);
        table.note(Outcome::Refused, 0);
        assert_eq!(table.next_ms(), MINUTE);
    }

    #[test]
    fn a_slow_reading_never_retries_in_a_hurry() {
        let mut table = Timetable::new(24 * 60 * MINUTE);
        table.note(Outcome::Offline, 0);
        assert_eq!(table.next_ms(), 15 * MINUTE);
    }

    #[test]
    fn waits_as_long_as_the_service_says_and_no_less_than_its_own() {
        let mut table = Timetable::new(MINUTE);
        table.note(Outcome::Limited(Some(30 * MINUTE)), 0);
        assert_eq!(table.next_ms(), 30 * MINUTE);
        assert_eq!(table.health(), Health::Limited);
        let mut table = Timetable::new(MINUTE);
        table.note(Outcome::Limited(Some(5)), 0);
        assert_eq!(table.next_ms(), MINUTE);
        table.note(Outcome::Limited(Some(i64::MAX)), 0);
        assert_eq!(table.next_ms(), LONGEST_ASKED);
    }

    #[test]
    fn a_clock_that_is_put_right_holds_nothing_up() {
        const YEAR: i64 = 365 * 24 * 60 * MINUTE;
        let mut table = Timetable::new(5 * MINUTE);
        // Asked while the PC's clock was a year ahead.
        table.note(Outcome::Fresh, YEAR);
        assert!(!table.due(YEAR + MINUTE));
        assert!(table.due(MINUTE), "put back");
        table.note(Outcome::Fresh, MINUTE);
        assert!(!table.due(2 * MINUTE), "and at its own pace again");
        assert!(table.due(YEAR), "put ahead");
        // Windows sets the clock a second or two now and then.
        assert!(!table.due(MINUTE - 2000));
        // Signed out stays so, whatever the clock does.
        table.note(Outcome::SignedOut, YEAR);
        assert!(!table.due(0));
    }

    #[test]
    fn signed_out_never_asks_until_it_starts_over() {
        let mut table = Timetable::new(MINUTE);
        table.note(Outcome::SignedOut, 0);
        assert!(!table.due(i64::MAX));
        table.reset();
        assert!(table.due(0));
    }

    #[test]
    fn the_network_coming_back_skips_the_wait_but_not_a_limit() {
        let mut table = Timetable::new(MINUTE);
        table.note(Outcome::Offline, 0);
        table.back_online();
        assert!(table.due(0));
        table.note(Outcome::Limited(None), 0);
        table.back_online();
        assert!(!table.due(0));
    }

    #[test]
    fn a_service_has_changed_once_three_answers_in_a_row_didnt_read() {
        let mut table = Timetable::new(MINUTE);
        let mut after = |outcome| {
            table.note(outcome, 0);
            table.health()
        };
        assert_eq!(after(Outcome::Unreadable), Health::Refused);
        assert_eq!(after(Outcome::Unreadable), Health::Refused);
        // Not reached in between: that says nothing about its answers.
        assert_eq!(after(Outcome::Offline), Health::Offline);
        assert_eq!(after(Outcome::Unreadable), Health::Changed);
        assert_eq!(after(Outcome::Unreadable), Health::Changed);
        assert_eq!(after(Outcome::Fresh), Health::Good);
        assert_eq!(after(Outcome::Unreadable), Health::Refused);
        assert_eq!(after(Outcome::Refused), Health::Refused);
        assert_eq!(after(Outcome::Unreadable), Health::Refused);
    }
}
