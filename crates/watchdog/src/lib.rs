//! The watchdog: a tiny separate process whose only job is to bring the
//! taskbar back when Kaleo Dock ends without doing it itself (crash, kill,
//! End task, panic). It also serves the uninstaller and the sign-in safety
//! net through `--restore`.

pub use taskbar_guard::QuietCall;

/// What the watchdog was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Internal, run by the app: start a detached `Watch` and print its pid.
    /// Going through this short-lived middle process means the watcher is
    /// not a child of the app, so "End task" or "End process tree" on the app
    /// in Task Manager does not take the watchdog with it.
    Spawn { pid: u32, created: u64 },
    /// Internal: wait for the app process to end, then restore.
    Watch { pid: u32, created: u64 },
    /// Restore now, unless the app is running. Used by the uninstaller, the
    /// sign-in safety net and by hand.
    Restore,
    /// Print the taskbar state as JSON. Used by the CI safety tests and
    /// "Copy diagnostics".
    Status,
    /// Internal, run by the app: one call to Windows' Do Not Disturb, with
    /// its answer printed as JSON. The app never makes these calls itself
    /// (see `taskbar_guard::QuietCall`).
    Quiet(QuietCall),
    /// Internal, run by the app's hang detector: print the call stack of
    /// one of the app's threads (`pid`, `tid`), one frame per line.
    Stack { pid: u32, tid: u32 },
    /// Run by the uninstaller (never on an update): delete every Credential
    /// Manager entry Kaleo Dock made for the user's accounts (`KaleoDock/*`).
    ForgetAccounts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

pub const USAGE: &str = "kaleo-watchdog --restore | --status";

/// Parses the command line (without the program name).
pub fn parse(args: &[String]) -> Result<Command, UsageError> {
    let flag = args.first().map(String::as_str);
    match (flag, args.len()) {
        (Some("--restore"), 1) => Ok(Command::Restore),
        (Some("--status"), 1) => Ok(Command::Status),
        (Some("--forget-accounts"), 1) => Ok(Command::ForgetAccounts),
        (Some("--spawn"), 3) => {
            let (pid, created) = parse_target(&args[1], &args[2])?;
            Ok(Command::Spawn { pid, created })
        }
        (Some("--watch"), 3) => {
            let (pid, created) = parse_target(&args[1], &args[2])?;
            Ok(Command::Watch { pid, created })
        }
        (Some("--stack"), 3) => {
            let (pid, tid) = parse_target(&args[1], &args[2])?;
            let tid = u32::try_from(tid).map_err(|_| UsageError(format!("bad thread id {tid}")))?;
            Ok(Command::Stack { pid, tid })
        }
        _ => {
            let words: Vec<&str> = args.iter().map(String::as_str).collect();
            QuietCall::from_args(&words)
                .map(Command::Quiet)
                .ok_or_else(|| UsageError(USAGE.to_owned()))
        }
    }
}

fn parse_target(pid: &str, created: &str) -> Result<(u32, u64), UsageError> {
    let pid = pid
        .parse()
        .map_err(|_| UsageError(format!("bad pid {pid:?}")))?;
    let created = created
        .parse()
        .map_err(|_| UsageError(format!("bad creation time {created:?}")))?;
    Ok((pid, created))
}

/// How many times a restore is tried while Explorer is unavailable (it may be
/// restarting), and how long to wait between tries. Bounded, so a missing
/// shell never keeps the watchdog alive.
pub const RESTORE_ATTEMPTS: u32 = 20;
pub const RESTORE_RETRY_DELAY_MS: u64 = 500;

/// After a restore, the watchdog checks that Windows kept the user's
/// auto-hide setting: first after a second, then every two seconds. It is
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

#[cfg(windows)]
mod accounts;
#[cfg(windows)]
pub mod run;
#[cfg(windows)]
mod stack;

#[cfg(test)]
mod tests {
    use super::*;
    use taskbar_guard::Origin;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_every_command() {
        assert_eq!(parse(&args(&["--restore"])), Ok(Command::Restore));
        assert_eq!(parse(&args(&["--status"])), Ok(Command::Status));
        assert_eq!(
            parse(&args(&["--forget-accounts"])),
            Ok(Command::ForgetAccounts)
        );
        assert!(parse(&args(&["--forget-accounts", "github"])).is_err());
        assert_eq!(
            parse(&args(&["--spawn", "42", "133"])),
            Ok(Command::Spawn {
                pid: 42,
                created: 133
            })
        );
        assert_eq!(
            parse(&args(&["--watch", "42", "133"])),
            Ok(Command::Watch {
                pid: 42,
                created: 133
            })
        );
        assert_eq!(
            parse(&args(&["--quiet-set", "on"])),
            Ok(Command::Quiet(QuietCall::Set(true, Origin::Manual)))
        );
        assert_eq!(
            parse(&args(&["--quiet-set-auto", "off"])),
            Ok(Command::Quiet(QuietCall::Set(false, Origin::Auto)))
        );
        assert_eq!(
            parse(&args(&["--quiet-check"])),
            Ok(Command::Quiet(QuietCall::Check))
        );
        assert_eq!(
            parse(&args(&["--stack", "42", "7"])),
            Ok(Command::Stack { pid: 42, tid: 7 })
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["--restore", "extra"])).is_err());
        assert!(parse(&args(&["--watch", "-1", "5"])).is_err());
        assert!(parse(&args(&["--watch", "1"])).is_err());
        assert!(parse(&args(&["--nope"])).is_err());
        assert!(parse(&args(&["--quiet-set"])).is_err());
        assert!(parse(&args(&["--stack", "42"])).is_err());
        assert!(parse(&args(&["--stack", "42", "4294967296"])).is_err());
    }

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
