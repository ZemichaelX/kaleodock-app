//! The Battery widget's figures: the charge over the last day, when the
//! charger came out, and how worn the battery is. Windows keeps no history
//! an app can read without admin rights, so the dock keeps its own from
//! the moment it starts, one sample each time the charge moves a percent
//! or the charger goes in or out.

use std::collections::VecDeque;

use crate::tray::Battery;

/// How far back the chart reaches, seconds.
pub const SPAN: u64 = 24 * 60 * 60;
/// The most samples kept: a day of one-percent steps and plug changes is
/// far fewer, so this only guards against a driver that reports wildly.
const MOST: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sample {
    /// Seconds since 1970.
    at: u64,
    percent: u8,
    plugged: bool,
}

/// The charge as the dock has seen it.
#[derive(Debug, Default)]
pub struct BatteryHistory {
    samples: VecDeque<Sample>,
    unplugged_at: Option<u64>,
}

/// A point on the chart: how long ago, and the charge then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub minutes_ago: u32,
    pub percent: u8,
}

impl BatteryHistory {
    /// None seen yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            samples: VecDeque::new(),
            unplugged_at: None,
        }
    }

    /// Notes the battery at `at` (seconds since 1970). A reading that
    /// changes nothing is left out.
    pub fn record(&mut self, at: u64, battery: Battery) {
        let sample = Sample {
            at,
            percent: battery.percent,
            plugged: battery.plugged,
        };
        if let Some(last) = self.samples.back() {
            if last.percent == sample.percent && last.plugged == sample.plugged {
                return;
            }
            if last.plugged && !sample.plugged {
                self.unplugged_at = Some(at);
            }
        }
        if sample.plugged {
            self.unplugged_at = None;
        }
        self.samples.push_back(sample);
        // Keep one sample from before the span, so the line starts at the
        // chart's left edge.
        while self.samples.len() > MOST
            || self
                .samples
                .get(1)
                .is_some_and(|next| next.at.saturating_add(SPAN) < at)
        {
            self.samples.pop_front();
        }
    }

    /// When the charger last came out, while the PC is still on battery
    /// and the dock saw it happen.
    #[must_use]
    pub fn unplugged_at(&self) -> Option<u64> {
        self.unplugged_at
    }

    /// The chart's points at `now`, oldest first, ending with the charge
    /// now. Each sample holds until the next, so a step is drawn where the
    /// charge moved; a sample from before the span starts the line at its
    /// left edge.
    #[must_use]
    pub fn points(&self, now: u64) -> Vec<Point> {
        let start = now.saturating_sub(SPAN);
        let ago =
            |at: u64| u32::try_from(now.saturating_sub(at.max(start)) / 60).unwrap_or(u32::MAX);
        let mut points: Vec<Point> = self
            .samples
            .iter()
            .filter(|sample| sample.at <= now)
            .map(|sample| Point {
                minutes_ago: ago(sample.at),
                percent: sample.percent,
            })
            .collect();
        // Two samples from before the span both sit at its edge: keep the
        // later.
        while points.len() > 1 && points[0].minutes_ago == points[1].minutes_ago {
            points.remove(0);
        }
        if let Some(last) = points.last().copied()
            && last.minutes_ago > 0
        {
            points.push(Point {
                minutes_ago: 0,
                percent: last.percent,
            });
        }
        points
    }
}

/// The battery's health: what it holds full as a share of what it held
/// new, 0 to 100. `None` when the driver reports nothing usable.
#[must_use]
pub fn health(designed: u32, full: u32) -> Option<u8> {
    if designed == 0 || full == 0 || designed == u32::MAX || full == u32::MAX {
        return None;
    }
    let share = (u64::from(full) * 100 + u64::from(designed) / 2) / u64::from(designed);
    // A new battery can hold a little more than its rating; it's still
    // whole.
    Some(u8::try_from(share.min(100)).unwrap_or(100))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery(percent: u8, plugged: bool) -> Battery {
        Battery {
            percent,
            charging: plugged && percent < 100,
            plugged,
        }
    }

    #[test]
    fn the_chart_runs_from_the_first_sample_to_now() {
        let mut history = BatteryHistory::default();
        history.record(1_000, battery(90, false));
        history.record(1_000 + 600, battery(89, false));
        history.record(1_000 + 600 + 30, battery(89, false));
        assert_eq!(
            history.points(1_000 + 1_800),
            vec![
                Point {
                    minutes_ago: 30,
                    percent: 90
                },
                Point {
                    minutes_ago: 20,
                    percent: 89
                },
                Point {
                    minutes_ago: 0,
                    percent: 89
                },
            ]
        );
    }

    #[test]
    fn a_day_old_sample_holds_the_left_edge() {
        let mut history = BatteryHistory::default();
        let day = SPAN;
        history.record(0, battery(100, true));
        history.record(10, battery(99, false));
        history.record(day + 3_600, battery(60, false));
        history.record(day + 7_200, battery(55, false));
        let points = history.points(day + 7_200);
        assert_eq!(
            points[0],
            Point {
                minutes_ago: 24 * 60,
                percent: 99
            }
        );
        assert_eq!(points.last().map(|point| point.percent), Some(55));
        assert_eq!(points.len(), 3);
    }

    #[test]
    fn the_unplugging_is_remembered_until_plugged_in_again() {
        let mut history = BatteryHistory::default();
        history.record(100, battery(80, false));
        assert_eq!(
            history.unplugged_at(),
            None,
            "unplugged before the dock started"
        );
        history.record(200, battery(80, true));
        history.record(300, battery(80, false));
        assert_eq!(history.unplugged_at(), Some(300));
        history.record(400, battery(79, false));
        assert_eq!(history.unplugged_at(), Some(300));
        history.record(500, battery(79, true));
        assert_eq!(history.unplugged_at(), None);
    }

    #[test]
    fn health_is_full_charge_over_design() {
        assert_eq!(health(50_000, 45_500), Some(91));
        assert_eq!(health(50_000, 52_000), Some(100));
        assert_eq!(health(0, 45_000), None);
        assert_eq!(health(50_000, u32::MAX), None);
    }

    #[test]
    fn samples_older_than_a_day_go() {
        let mut history = BatteryHistory::default();
        for minute in 0..(3 * 24 * 60) {
            history.record(
                minute * 60,
                battery(u8::try_from(minute % 100).unwrap_or(0), false),
            );
        }
        // A day of minutes, the one on the span's edge, and the one before.
        assert!(
            history.samples.len() <= 24 * 60 + 2,
            "{}",
            history.samples.len()
        );
    }
}
