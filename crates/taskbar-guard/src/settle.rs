//! How a restore is verified: Windows sometimes puts the auto-hide setting
//! back moments after it was set, so the journal stays until the user's
//! setting has held for a while.

/// After a restore, the watchdog (or a copy that starts with the dock off)
/// checks that Windows kept the user's auto-hide setting: first after a second, then every two seconds. It is
/// done once the setting held at three checks in a row (five seconds), and
/// gives up after ten checks if Windows keeps changing it back. The journal
/// stays until then, so the next start never mistakes our value for the
/// user's.
#[derive(Debug, Default)]
pub struct Settle {
    checks: u32,
    held_in_a_row: u32,
}

/// What [`Settle`] says to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettleStep {
    Wait(std::time::Duration),
    Verified,
    GiveUp,
}

impl Settle {
    const FIRST_DELAY_MS: u64 = 1000;
    const DELAY_MS: u64 = 2000;
    const HELD_IN_A_ROW: u32 = 3;
    const MAX_CHECKS: u32 = 10;

    /// How long to wait before the next check.
    #[must_use]
    pub fn delay(&self) -> std::time::Duration {
        std::time::Duration::from_millis(if self.checks == 0 {
            Self::FIRST_DELAY_MS
        } else {
            Self::DELAY_MS
        })
    }

    /// Records one check and says what comes next.
    pub fn record(&mut self, held: bool) -> SettleStep {
        self.checks += 1;
        self.held_in_a_row = if held { self.held_in_a_row + 1 } else { 0 };
        if self.held_in_a_row >= Self::HELD_IN_A_ROW {
            SettleStep::Verified
        } else if self.checks >= Self::MAX_CHECKS {
            SettleStep::GiveUp
        } else {
            SettleStep::Wait(self.delay())
        }
    }
}

/// After a restore that did not see the taskbar on screen, how often the
/// watchdog looks and asks again: a quarter second first, each gap twice the
/// last up to 8 s, for at least [`ShowRetry::AT_LEAST`]. The journal and the
/// sign-in safety net stay until it is seen.
#[derive(Debug, Default)]
pub struct ShowRetry {
    waited: std::time::Duration,
    next: Option<std::time::Duration>,
}

impl ShowRetry {
    pub const AT_LEAST: std::time::Duration = std::time::Duration::from_mins(1);
    const FIRST: std::time::Duration = std::time::Duration::from_millis(250);
    const LONGEST: std::time::Duration = std::time::Duration::from_secs(8);

    /// The next gap to wait before looking again, or `None` once it has
    /// waited [`Self::AT_LEAST`].
    pub fn next_gap(&mut self) -> Option<std::time::Duration> {
        if self.waited >= Self::AT_LEAST {
            return None;
        }
        let gap = self.next.unwrap_or(Self::FIRST);
        self.next = Some((gap * 2).min(Self::LONGEST));
        self.waited += gap;
        Some(gap)
    }

    /// How long it has waited so far.
    #[must_use]
    pub fn waited(&self) -> std::time::Duration {
        self.waited
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_that_holds_is_verified_after_five_seconds() {
        let mut settle = Settle::default();
        let mut waited = settle.delay();
        let last = loop {
            match settle.record(true) {
                SettleStep::Wait(delay) => waited += delay,
                other => break other,
            }
        };
        assert_eq!(last, SettleStep::Verified);
        assert_eq!(waited, std::time::Duration::from_secs(5));
    }

    #[test]
    fn a_change_back_starts_the_count_again() {
        let mut settle = Settle::default();
        assert!(matches!(settle.record(true), SettleStep::Wait(_)));
        assert!(matches!(settle.record(false), SettleStep::Wait(_)));
        assert!(matches!(settle.record(true), SettleStep::Wait(_)));
        assert!(matches!(settle.record(true), SettleStep::Wait(_)));
        assert_eq!(settle.record(true), SettleStep::Verified);
    }

    #[test]
    fn gives_up_if_windows_keeps_changing_it_back() {
        let mut settle = Settle::default();
        let mut steps = 0;
        let last = loop {
            steps += 1;
            match settle.record(false) {
                SettleStep::Wait(_) => {}
                other => break other,
            }
        };
        assert_eq!(last, SettleStep::GiveUp);
        assert_eq!(steps, 10);
    }

    #[test]
    fn a_taskbar_not_seen_is_asked_for_again_for_at_least_a_minute() {
        let mut retry = ShowRetry::default();
        let mut gaps = Vec::new();
        while let Some(gap) = retry.next_gap() {
            gaps.push(gap.as_millis());
        }
        assert_eq!(&gaps[..6], &[250, 500, 1000, 2000, 4000, 8000]);
        assert!(gaps.iter().all(|gap| *gap <= 8000));
        assert!(retry.waited() >= ShowRetry::AT_LEAST);
        assert!(retry.waited() < ShowRetry::AT_LEAST + std::time::Duration::from_secs(8));
    }
}
