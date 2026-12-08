//! The watchdog: a tiny separate process whose only job is to bring the
//! taskbar back when Kaleo Dock ends without doing it itself (crash, kill,
//! End task, panic). It also serves the uninstaller and the sign-in safety
//! net through `--restore`.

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
        (Some("--spawn"), 3) => {
            let (pid, created) = parse_target(&args[1], &args[2])?;
            Ok(Command::Spawn { pid, created })
        }
        (Some("--watch"), 3) => {
            let (pid, created) = parse_target(&args[1], &args[2])?;
            Ok(Command::Watch { pid, created })
        }
        _ => Err(UsageError(USAGE.to_owned())),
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

#[cfg(windows)]
pub mod run;

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_every_command() {
        assert_eq!(parse(&args(&["--restore"])), Ok(Command::Restore));
        assert_eq!(parse(&args(&["--status"])), Ok(Command::Status));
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
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["--restore", "extra"])).is_err());
        assert!(parse(&args(&["--watch", "-1", "5"])).is_err());
        assert!(parse(&args(&["--watch", "1"])).is_err());
        assert!(parse(&args(&["--nope"])).is_err());
    }
}
