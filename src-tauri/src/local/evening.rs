//! Warm screen's hours. The page can't keep them, for the same reason as
//! [`super::ring`], so it says when the tint is on over the next days and
//! this switches it at each end.
//!
//! Between two ends the tint is the user's: turned off by hand in the
//! evening it stays off until the next one. Without hours the thread waits
//! without waking; with them it looks at the clock once a minute, as the
//! PC may have slept or its clock been set.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tracing::{info, warn};

use super::activity::Stretch;
use super::ring;

/// The longest wait between two looks at the clock.
const LOOK_AGAIN: i64 = 60_000;
/// The most evenings one widget may say ahead.
const MOST: usize = 32;

#[derive(Debug, Default)]
struct Plan {
    /// By widget; they share their settings, so any of them will do.
    hours: HashMap<u32, Vec<Stretch>>,
    /// What the hours last asked for.
    wanted: Option<bool>,
}

impl Plan {
    fn set(&mut self, widget: u32, hours: Option<Vec<Stretch>>) {
        match hours {
            Some(mut hours) => {
                hours.truncate(MOST);
                self.hours.insert(widget, hours);
            }
            None => {
                self.hours.remove(&widget);
            }
        }
    }

    fn all(&self) -> impl Iterator<Item = &Stretch> {
        self.hours.values().flatten()
    }

    /// The tint to switch to now, if an end was passed since the last look.
    fn turn(&mut self, now: i64) -> Option<bool> {
        if self.hours.is_empty() {
            // It stays as it is.
            self.wanted = None;
            return None;
        }
        let wanted = self.all().any(|one| one.from <= now && now < one.to);
        let was = self.wanted.replace(wanted);
        // Hours just set don't turn off a tint that is on by hand.
        (was != Some(wanted) && (was.is_some() || wanted)).then_some(wanted)
    }

    /// When a tint that is on now goes off.
    fn off_at(&self, now: i64) -> Option<i64> {
        self.all().map(|one| one.to).filter(|to| *to > now).min()
    }

    fn wait(&self, now: i64) -> Option<Duration> {
        let next = self
            .all()
            .flat_map(|one| [one.from, one.to])
            .filter(|end| *end > now)
            .min()?;
        let wait = (next - now).clamp(0, LOOK_AGAIN);
        Some(Duration::from_millis(u64::try_from(wait).unwrap_or(0)))
    }
}

static PLAN: Mutex<Option<Plan>> = Mutex::new(None);
static WAKE: Mutex<Option<Sender<()>>> = Mutex::new(None);

fn with<T>(change: impl FnOnce(&mut Plan) -> T) -> T {
    let mut plan = PLAN.lock().unwrap_or_else(PoisonError::into_inner);
    change(plan.get_or_insert_default())
}

/// The hours `widget` wants the tint on, in place of the ones it had, or
/// none. `switch` turns the tint on and off.
pub fn set(widget: u32, hours: Option<Vec<Stretch>>, switch: fn(bool)) {
    let none = hours.is_none();
    with(|plan| plan.set(widget, hours));
    let mut wake = WAKE.lock().unwrap_or_else(PoisonError::into_inner);
    if wake.is_none() {
        if none {
            return;
        }
        let (ask, asked) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("evening".into())
            .spawn(move || run(&asked, switch));
        if let Err(err) = thread {
            warn!(%err, "evening: no thread, the tint isn't switched by itself");
            return;
        }
        *wake = Some(ask);
    }
    if let Some(ask) = wake.as_ref() {
        let _ = ask.send(());
    }
}

/// When a tint that is on now goes off by itself, if it does.
pub fn off_at() -> Option<i64> {
    with(|plan| plan.off_at(ring::now()))
}

fn run(asked: &Receiver<()>, switch: fn(bool)) {
    loop {
        let now = ring::now();
        let (turn, wait) = with(|plan| (plan.turn(now), plan.wait(now)));
        if let Some(on) = turn {
            info!(on, "evening: the warm screen's hours");
            switch(on);
        }
        let ask = match wait {
            Some(wait) => asked.recv_timeout(wait),
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if matches!(ask, Err(RecvTimeoutError::Disconnected)) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hours(ends: &[(i64, i64)]) -> Option<Vec<Stretch>> {
        Some(
            ends.iter()
                .map(|(from, to)| Stretch {
                    from: *from,
                    to: *to,
                })
                .collect(),
        )
    }

    #[test]
    fn switches_at_each_end_and_only_then() {
        let mut plan = Plan::default();
        plan.set(1, hours(&[(100, 200), (300, 400)]));
        assert_eq!(plan.turn(50), None);
        assert_eq!(plan.turn(100), Some(true));
        // Turned off by hand: the next look leaves it.
        assert_eq!(plan.turn(150), None);
        assert_eq!(plan.turn(200), Some(false));
        assert_eq!(plan.turn(300), Some(true));
    }

    #[test]
    fn starting_in_the_evening_turns_it_on_once() {
        let mut plan = Plan::default();
        plan.set(1, hours(&[(100, 200)]));
        assert_eq!(plan.turn(150), Some(true));
        // The page came back and said the same again.
        plan.set(1, hours(&[(100, 200)]));
        assert_eq!(plan.turn(160), None);
    }

    #[test]
    fn new_hours_count_from_now() {
        let mut plan = Plan::default();
        plan.set(1, hours(&[(100, 200)]));
        assert_eq!(plan.turn(150), Some(true));
        plan.set(1, hours(&[(170, 200)]));
        assert_eq!(plan.turn(160), Some(false));
        plan.set(1, hours(&[(155, 200)]));
        assert_eq!(plan.turn(161), Some(true));
    }

    #[test]
    fn without_hours_the_tint_stays_as_it_is() {
        let mut plan = Plan::default();
        plan.set(1, hours(&[(100, 200)]));
        assert_eq!(plan.turn(150), Some(true));
        plan.set(1, None);
        assert_eq!(plan.turn(160), None);
        assert_eq!(plan.turn(250), None);
        assert_eq!(plan.wait(160), None);
        assert_eq!(plan.off_at(160), None);
    }

    #[test]
    fn an_end_passed_asleep_still_counts() {
        let mut plan = Plan::default();
        plan.set(1, hours(&[(100, 200)]));
        assert_eq!(plan.turn(150), Some(true));
        assert_eq!(plan.turn(5_000), Some(false));
    }

    #[test]
    fn looks_at_the_clock_every_minute() {
        let mut plan = Plan::default();
        plan.set(1, hours(&[(1_000_000, 2_000_000)]));
        assert_eq!(plan.wait(0), Some(Duration::from_mins(1)));
        assert_eq!(plan.wait(999_500), Some(Duration::from_millis(500)));
        assert_eq!(plan.wait(2_000_000), None);
        // On by hand in the afternoon, it goes off with the night's end.
        assert_eq!(plan.off_at(0), Some(2_000_000));
        assert_eq!(plan.off_at(1_500_000), Some(2_000_000));
    }
}
