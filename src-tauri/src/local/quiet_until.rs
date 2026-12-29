//! Do not disturb until a time. The switch itself is `quiet.rs`'s; this
//! counts, so it ends while the page sleeps.
//!
//! It is switched on as Kaleo's own change, and that decides what an exit
//! does (`QuietJournal::owed`): one that Kaleo turned on goes off, since
//! its timer ends with Kaleo and Windows would be left changed with no end.
//! One that was on in Windows before stays on. Should this ever use a
//! Windows focus session, which holds its own end, an exit leaves that one
//! running. The end is the user's own choice and stays. Switched off by
//! hand before then, in Kaleo or in Windows, it is over.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use kaleo_core::wall;
use tracing::{info, warn};

use super::ring;

/// The longest wait between two looks at the clock: the PC may have slept.
const LOOK_AGAIN: i64 = 60_000;
/// Before the end is asked for again, while Windows doesn't answer.
const TRY_AGAIN: i64 = 5_000;
/// The furthest end.
const LONGEST: i64 = 24 * 3_600_000;

#[derive(Debug, Default)]
struct Timed {
    /// When it began and ends, in milliseconds since 1970.
    on: Option<(i64, i64)>,
    /// What the clock shows at the end, if that is what it goes by: the
    /// morning is where the PC is.
    wall: Option<i64>,
    /// A thread counts.
    counts: bool,
}

/// What the thread does next.
#[derive(Debug, PartialEq, Eq)]
enum Turn {
    Wait(i64),
    End,
    Over,
}

impl Timed {
    fn start(&mut self, to: i64, now: i64) -> bool {
        let fits = to > now && to - now <= LONGEST;
        if fits {
            // A new end for one that runs keeps its beginning.
            let from = self.on.map_or(now, |(from, _)| from);
            self.on = Some((from, to));
            self.wall = None;
        }
        fits
    }

    /// The PC may be in another time zone, whose clock `shown` is. True when
    /// it ends at another moment there; at once if the clock went past it.
    fn time_set(&mut self, now: i64, shown: impl Fn(i64) -> i64) -> bool {
        let (Some((from, to)), Some(wall)) = (self.on, self.wall) else {
            return false;
        };
        let end = wall::moved(to, wall, now, shown).unwrap_or(now);
        self.on = Some((from, end));
        end != to
    }

    fn turn(&self, now: i64) -> Turn {
        match self.on {
            None => Turn::Over,
            Some((_, to)) if now >= to => Turn::End,
            Some((_, to)) => Turn::Wait((to - now).min(LOOK_AGAIN)),
        }
    }

    /// Windows' answer. `false` while it is still thinking says nothing.
    fn heard(&mut self, on: bool, pending: bool) -> bool {
        let over = !on && !pending && self.on.is_some();
        if over {
            self.on = None;
        }
        over
    }
}

static TIMED: Mutex<Timed> = Mutex::new(Timed {
    on: None,
    wall: None,
    counts: false,
});
static CHANGED: Condvar = Condvar::new();

fn timed() -> MutexGuard<'static, Timed> {
    TIMED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// When it began and when it ends.
pub fn read() -> Option<(i64, i64)> {
    timed().on
}

/// The PC's clock or its time zone was set. A wait that was running is
/// stale either way.
#[cfg(windows)]
pub fn time_set() {
    let moved = timed().time_set(ring::now(), ring::shown);
    CHANGED.notify_all();
    if moved {
        info!("do not disturb: its end moved with the time zone");
        crate::notifications::quiet_end_changed();
    }
}

/// Do not disturb until `to`, when the clock shows `wall` if it goes by that.
pub fn start(to: i64, wall: Option<i64>) {
    let mut now_on = timed();
    if !now_on.start(to, ring::now()) {
        return;
    }
    now_on.wall = wall;
    #[cfg(windows)]
    {
        // On for a Scene already, it goes by this end from now on.
        crate::scenes::by_hand(true);
        crate::tray::set_quiet_auto(true);
    }
    info!("do not disturb: on until a time");
    if now_on.counts {
        CHANGED.notify_all();
    } else {
        let started = std::thread::Builder::new()
            .name("quiet until".into())
            .spawn(count);
        match started {
            Ok(_) => now_on.counts = true,
            Err(err) => warn!(%err, "do not disturb: no thread, it won't end by itself"),
        }
    }
    drop(now_on);
    // It may have been on already, and then no switch tells the widget.
    #[cfg(windows)]
    crate::notifications::quiet_end_changed();
}

/// The tray thread has news of Do not disturb.
pub fn heard(on: bool, pending: bool) {
    if timed().heard(on, pending) {
        info!("do not disturb: over");
        CHANGED.notify_all();
    }
}

fn count() {
    let mut now_on = timed();
    loop {
        let wait = match now_on.turn(ring::now()) {
            Turn::Over => break,
            Turn::Wait(ms) => ms,
            Turn::End => {
                #[cfg(windows)]
                crate::tray::set_quiet(false);
                TRY_AGAIN
            }
        };
        let wait = Duration::from_millis(u64::try_from(wait).unwrap_or(0));
        now_on = CHANGED
            .wait_timeout(now_on, wait)
            .map_or_else(|err| err.into_inner().0, |(guard, _)| guard);
    }
    now_on.counts = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    #[test]
    fn it_waits_and_then_ends() {
        let mut timed = Timed::default();
        assert_eq!(timed.turn(0), Turn::Over);
        assert!(timed.start(30 * MINUTE, 0));
        assert_eq!(timed.turn(0), Turn::Wait(LOOK_AGAIN));
        assert_eq!(timed.turn(30 * MINUTE - 5), Turn::Wait(5));
        // Also hours late, after a sleep.
        assert_eq!(timed.turn(300 * MINUTE), Turn::End);
        // It asks until Windows says it is off.
        assert!(!timed.heard(true, true));
        assert_eq!(timed.turn(300 * MINUTE), Turn::End);
        assert!(timed.heard(false, false));
        assert_eq!(timed.turn(300 * MINUTE), Turn::Over);
    }

    #[test]
    fn switched_off_by_hand_it_is_over() {
        let mut timed = Timed::default();
        timed.start(30 * MINUTE, 0);
        // Windows hasn't switched it on yet.
        assert!(!timed.heard(false, true));
        assert!(!timed.heard(true, false));
        assert!(timed.heard(false, false));
        assert_eq!(timed.on, None);
        assert!(!timed.heard(false, false));
    }

    #[test]
    fn the_morning_is_where_the_pc_is() {
        const HOUR: i64 = 60 * MINUTE;
        let east = |at: i64| at + 8 * HOUR;
        // Until 07:00 on a clock that shows UTC, from 22:00 the day before.
        let (seven, evening) = (31 * HOUR, 22 * HOUR);
        let mut timed = Timed::default();
        timed.start(seven, evening);
        timed.wall = Some(seven);
        assert!(!timed.time_set(evening, |at| at));
        assert!(timed.time_set(evening, east));
        assert_eq!(timed.on, Some((evening, 23 * HOUR)));
        // Past seven there already: it is over.
        timed.start(seven, evening);
        timed.wall = Some(seven);
        assert!(timed.time_set(24 * HOUR, east));
        assert_eq!(timed.turn(24 * HOUR), Turn::End);
        // Half an hour is one anywhere.
        timed.start(24 * HOUR + 30 * MINUTE, 24 * HOUR);
        assert!(!timed.time_set(24 * HOUR, east));
        assert_eq!(timed.on, Some((evening, 24 * HOUR + 30 * MINUTE)));
    }

    #[test]
    fn another_end_keeps_the_beginning() {
        let mut timed = Timed::default();
        timed.start(30 * MINUTE, 0);
        timed.start(60 * MINUTE, 10 * MINUTE);
        assert_eq!(timed.on, Some((0, 60 * MINUTE)));
        assert!(!timed.start(5 * MINUTE, 10 * MINUTE));
        assert!(!timed.start(LONGEST + 11 * MINUTE, 10 * MINUTE));
        assert_eq!(timed.on, Some((0, 60 * MINUTE)));
    }
}
