//! A stream's figures over time, from OBS' running totals. Totals make a
//! gap harmless: what was sent while no widget was seen is spread over it.

use std::collections::VecDeque;

/// Kept a little past the longest chart, 30 minutes.
const KEPT_MS: i64 = 31 * 60_000;
/// The bitrate now is what went out in the last few seconds.
const NOW_MS: i64 = 6_000;
/// The bitrate's chart: a point for every 10 seconds, over 10 minutes.
const POINT_MS: i64 = 10_000;
const POINTS: i64 = 60;
const MINUTE: i64 = 60_000;
/// The drops' chart: a bar a minute.
pub const BARS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub at_ms: i64,
    pub bytes: u64,
    pub skipped: u32,
    pub frames: u32,
}

#[derive(Debug, Default)]
pub struct Track {
    samples: VecDeque<Sample>,
}

impl Track {
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn add(&mut self, sample: Sample) {
        // Totals only grow. Fewer is another count: OBS started over. An
        // earlier time is another clock: the PC's was put back.
        if self.samples.back().is_some_and(|last| {
            sample.bytes < last.bytes || sample.skipped < last.skipped || sample.at_ms < last.at_ms
        }) {
            self.samples.clear();
        }
        self.samples.push_back(sample);
        while self
            .samples
            .front()
            .is_some_and(|first| first.at_ms < sample.at_ms - KEPT_MS)
        {
            self.samples.pop_front();
        }
    }

    /// What went out lately; `None` with one sample.
    #[must_use]
    pub fn kbps(&self) -> Option<u32> {
        let last = self.samples.back()?;
        let from = self
            .samples
            .iter()
            .rev()
            .skip(1)
            .take_while(|sample| sample.at_ms >= last.at_ms - NOW_MS)
            .last()
            .or_else(|| self.samples.iter().rev().nth(1))?;
        rate(from.at_ms, last.at_ms, precise(last.bytes - from.bytes))
    }

    /// The bitrate every 10 seconds, oldest first, as far back as was seen.
    #[must_use]
    pub fn curve(&self) -> Vec<u32> {
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else {
            return Vec::new();
        };
        let end = last.at_ms / POINT_MS * POINT_MS;
        (0..POINTS)
            .rev()
            .map(|back| end - back * POINT_MS)
            .filter(|to| to - POINT_MS >= first.at_ms)
            .filter_map(|to| {
                let bytes = |at| self.total(at, |sample| precise(sample.bytes));
                rate(to - POINT_MS, to, bytes(to) - bytes(to - POINT_MS))
            })
            .collect()
    }

    /// Frames dropped in each of the last 30 minutes, this one last.
    #[must_use]
    pub fn drops(&self) -> Vec<u32> {
        let Some(last) = self.samples.back() else {
            return Vec::new();
        };
        let minute = last.at_ms / MINUTE * MINUTE;
        // Rounded totals, so the bars add up to the drops.
        let skipped = |at| near(self.total(at, |sample| f64::from(sample.skipped)));
        (0..BARS)
            .rev()
            .map(|back| minute - back * MINUTE)
            .map(|from| skipped(from + MINUTE).saturating_sub(skipped(from)))
            .collect()
    }

    /// The share of the last minute's frames that was dropped, 0 to 1.
    #[must_use]
    pub fn lately(&self) -> f64 {
        let Some(last) = self.samples.back() else {
            return 0.0;
        };
        let from = last.at_ms - MINUTE;
        let frames = f64::from(last.frames) - self.total(from, |sample| f64::from(sample.frames));
        let skipped =
            f64::from(last.skipped) - self.total(from, |sample| f64::from(sample.skipped));
        if frames > 0.0 {
            (skipped / frames).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// A total at some time, in between two samples if need be.
    fn total(&self, at_ms: i64, of: impl Fn(&Sample) -> f64) -> f64 {
        let next = self.samples.partition_point(|sample| sample.at_ms <= at_ms);
        let before = next
            .checked_sub(1)
            .and_then(|index| self.samples.get(index));
        match (before, self.samples.get(next)) {
            (Some(a), Some(b)) => {
                let part = span(a.at_ms, at_ms) / span(a.at_ms, b.at_ms);
                of(a) + (of(b) - of(a)) * part
            }
            (Some(only), None) | (None, Some(only)) => of(only),
            (None, None) => 0.0,
        }
    }
}

#[expect(clippy::cast_precision_loss, reason = "a chart needs no 53rd bit")]
fn precise(bytes: u64) -> f64 {
    bytes as f64
}

#[expect(clippy::cast_precision_loss, reason = "half an hour of ms at most")]
fn span(from_ms: i64, to_ms: i64) -> f64 {
    (to_ms - from_ms) as f64
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a cast from f64 to u32 stops at the ends"
)]
fn near(value: f64) -> u32 {
    value.round() as u32
}

/// Bytes over ms as kilobits per second.
#[must_use]
pub fn rate(from_ms: i64, to_ms: i64, bytes: f64) -> Option<u32> {
    (to_ms > from_ms).then(|| near(bytes * 8.0 / span(from_ms, to_ms)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 6000 kbps and 60 frames a second, a sample every 2 seconds.
    fn steady(track: &mut Track, from_s: i64, to_s: i64, skipped: impl Fn(i64) -> u32) {
        for at in (from_s..=to_s).step_by(2) {
            let seconds = u64::try_from(at).unwrap_or(0);
            track.add(Sample {
                at_ms: at * 1000,
                bytes: seconds * 750_000,
                skipped: skipped(at),
                frames: u32::try_from(seconds * 60).unwrap_or(0),
            });
        }
    }

    #[test]
    fn a_steady_stream_reads_steady() {
        let mut track = Track::default();
        assert_eq!(track.kbps(), None);
        steady(&mut track, 0, 700, |_| 0);
        assert_eq!(track.kbps(), Some(6000));
        assert_eq!(track.curve(), vec![6000; 60]);
        assert_eq!(track.drops(), vec![0; 30]);
        assert!(track.lately() < f64::EPSILON);
    }

    #[test]
    fn the_curve_starts_when_the_stream_was_first_seen() {
        let mut track = Track::default();
        steady(&mut track, 1000, 1030, |_| 0);
        assert_eq!(track.curve(), vec![6000; 3]);
    }

    #[test]
    fn a_gap_is_spread_over_its_time() {
        let mut track = Track::default();
        steady(&mut track, 0, 60, |_| 0);
        steady(&mut track, 300, 320, |_| 0);
        assert_eq!(track.curve(), vec![6000; 32]);
        assert_eq!(track.kbps(), Some(6000));
    }

    #[test]
    fn a_clock_that_is_put_back_starts_over() {
        let mut track = Track::default();
        steady(&mut track, 7200, 7300, |_| 0);
        let bytes = 7302 * 750_000;
        for at in 0..2 {
            track.add(Sample {
                at_ms: 100_000 + at * 2000,
                bytes: bytes + u64::try_from(at).unwrap_or(0) * 1_500_000,
                skipped: 0,
                frames: 0,
            });
        }
        assert_eq!(track.kbps(), Some(6000));
    }

    #[test]
    fn drops_land_in_their_minute() {
        let mut track = Track::default();
        steady(&mut track, 0, 330, |at| if at < 200 { 0 } else { 38 });
        let drops = track.drops();
        assert_eq!(drops.len(), 30);
        // 200 s is in the fourth minute; the last bar is the sixth.
        assert_eq!(drops.iter().sum::<u32>(), 38);
        assert_eq!(drops[27], 38);
        assert!(track.lately() < f64::EPSILON);
        steady(&mut track, 332, 360, |_| 398);
        assert!((track.lately() - 0.1).abs() < 0.001, "{}", track.lately());
    }

    #[test]
    fn forgets_what_no_chart_shows_and_a_count_that_starts_over() {
        let mut track = Track::default();
        steady(&mut track, 0, 4000, |_| 0);
        assert!(track.samples.len() <= 931);
        steady(&mut track, 0, 2, |_| 0);
        assert_eq!(track.samples.len(), 2);
    }
}
