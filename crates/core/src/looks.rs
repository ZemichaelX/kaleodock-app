//! When to look at something Windows says has changed, where one change
//! brings a burst of notices and the thing itself may be there only after
//! the last one: at once, and twice more once the notices have stopped.
//! After that, nothing until the next notice.

use std::time::{Duration, Instant};

/// After the last notice: the first look for what came with it, the second
/// for what Windows names a moment later.
const AFTER: [Duration; 2] = [Duration::from_millis(150), Duration::from_secs(1)];
/// While notices keep coming, at most one look in this time.
const APART: Duration = Duration::from_millis(300);

/// The looks still due.
#[derive(Debug, Default)]
pub struct Looks(Option<Open>);

#[derive(Debug)]
struct Open {
    heard: Instant,
    looked: Instant,
    /// How many of [`AFTER`] are done since `heard`.
    done: usize,
}

impl Looks {
    /// A notice came: whether to look now.
    pub fn heard(&mut self, now: Instant) -> bool {
        let looked = self.0.as_ref().map(|open| open.looked);
        let look = looked.is_none_or(|at| now.saturating_duration_since(at) >= APART);
        self.0 = Some(Open {
            heard: now,
            looked: if look { now } else { looked.unwrap_or(now) },
            done: 0,
        });
        look
    }

    /// How long until the next look is due; `None` while none is, and
    /// nothing wakes until the next notice.
    #[must_use]
    pub fn left(&self, now: Instant) -> Option<Duration> {
        let open = self.0.as_ref()?;
        let due = open.heard + *AFTER.get(open.done)?;
        Some(due.saturating_duration_since(now))
    }

    /// No notice came until now: whether to look. The last of them ends
    /// the burst.
    pub fn quiet(&mut self, now: Instant) -> bool {
        if self.left(now) != Some(Duration::ZERO) {
            return false;
        }
        if let Some(open) = self.0.as_mut() {
            open.done += 1;
            open.looked = now;
            if open.done == AFTER.len() {
                self.0 = None;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs notices at `at` (in ms) and says when it looked.
    fn looks(at: &[u64]) -> Vec<u64> {
        let start = Instant::now();
        let time = |ms| start + Duration::from_millis(ms);
        let mut looks = Looks::default();
        let mut seen = Vec::new();
        for ms in 0..5000 {
            if at.contains(&ms) && looks.heard(time(ms)) {
                seen.push(ms);
            }
            if looks.left(time(ms)) == Some(Duration::ZERO) && looks.quiet(time(ms)) {
                seen.push(ms);
            }
        }
        assert_eq!(looks.left(time(5000)), None, "nothing wakes afterwards");
        seen
    }

    #[test]
    fn one_notice_is_looked_at_at_once_and_twice_after() {
        assert_eq!(looks(&[100]), [100, 250, 1100]);
        assert_eq!(looks(&[]), [0; 0]);
    }

    #[test]
    fn a_burst_is_no_look_for_each_notice() {
        assert_eq!(looks(&[0, 5, 9, 20, 21, 40]), [0, 190, 1040]);
    }

    #[test]
    fn a_burst_that_goes_on_is_looked_at_in_between() {
        let all: Vec<u64> = (0..=1000).step_by(50).collect();
        assert_eq!(looks(&all), [0, 300, 600, 900, 1150, 2000]);
    }

    #[test]
    fn a_new_change_after_the_first_is_looked_at_at_once() {
        assert_eq!(looks(&[0, 2000]), [0, 150, 1000, 2000, 2150, 3000]);
        assert_eq!(looks(&[0, 600]), [0, 150, 600, 750, 1600]);
    }
}
