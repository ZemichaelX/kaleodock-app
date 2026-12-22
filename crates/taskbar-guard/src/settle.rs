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
}
