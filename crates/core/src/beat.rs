//! One reading a beat: the pages read on one shared timer, and everyone
//! who asks in the same beat gets the same reading. The beat is the PC's
//! clock, which every page follows, so the desktop's widgets and the dock's
//! tiles share readings though they are separate pages.

use std::time::{Duration, Instant};

/// How often the pages read, in ms: `READ_EVERY` in
/// `src/widgets/useReading.ts`. Every page reads just after a whole
/// multiple of it, so the desktop and the dock ask in the same beat.
const BEAT_MS: u128 = 2000;
/// A reading this young is shared into the next beat too: a rate measured
/// over a few milliseconds would be noise.
const SOON: Duration = Duration::from_millis(500);

/// When a reading was made: on the PC's own clock, and in which beat of
/// the pages' shared timer.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    pub at: Instant,
    beat: u128,
}

impl Moment {
    #[must_use]
    pub fn now() -> Self {
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        Self {
            at: Instant::now(),
            beat: since / BEAT_MS,
        }
    }
}

/// The last reading of a kind, for everyone who asks in the same beat:
/// widgets of a kind on the desktop and pinned to the dock cost one.
pub struct Kept<T>(Option<(Moment, T)>);

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: Clone> Kept<T> {
    /// The reading, if it still stands at `now` and is `enough`.
    pub fn get(&self, now: Moment, enough: impl Fn(&T) -> bool) -> Option<T> {
        let (read, value) = self.0.as_ref()?;
        let stands = read.beat == now.beat || now.at.duration_since(read.at) < SOON;
        (stands && enough(value)).then(|| value.clone())
    }

    pub fn keep(&mut self, now: Moment, value: T) {
        self.0 = Some((now, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page that reads through `kept` at `ms` since `start`, counting the
    /// readings made.
    fn ask(kept: &mut Kept<u32>, start: Instant, ms: u64, made: &mut u32) -> u32 {
        let now = Moment {
            at: start + Duration::from_millis(ms),
            beat: u128::from(ms) / BEAT_MS,
        };
        kept.get(now, |_| true).unwrap_or_else(|| {
            *made += 1;
            kept.keep(now, *made);
            *made
        })
    }

    #[test]
    fn two_pages_in_one_beat_cost_one_reading() {
        let (start, mut kept, mut made) = (Instant::now(), Kept::default(), 0);
        for beat in 0..5 {
            // The desktop just after the beat, the dock whenever it gets to
            // it, however late in the beat.
            let first = ask(&mut kept, start, beat * 2000 + 15, &mut made);
            let second = ask(&mut kept, start, beat * 2000 + 400 * beat, &mut made);
            assert_eq!(first, second);
        }
        // One a beat, and never a beat without a new one.
        assert_eq!(made, 5);
    }

    #[test]
    fn a_reading_just_made_stands_in_the_next_beat() {
        let (start, mut kept, mut made) = (Instant::now(), Kept::default(), 0);
        ask(&mut kept, start, 1_900, &mut made);
        ask(&mut kept, start, 2_015, &mut made);
        assert_eq!(made, 1);
        ask(&mut kept, start, 4_015, &mut made);
        assert_eq!(made, 2);
    }

    #[test]
    fn a_reading_that_says_too_little_is_made_again() {
        let mut kept = Kept::default();
        let now = Moment::now();
        kept.keep(now, 0_u32);
        assert_eq!(kept.get(now, |apps| *apps >= 3), None);
        assert_eq!(kept.get(now, |_| true), Some(0));
    }
}
