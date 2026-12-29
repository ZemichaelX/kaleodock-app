//! The watchdog: a tiny separate process whose only job is to bring the
//! taskbar back when Kaleo Dock ends without doing it itself (crash, kill,
//! End task, panic). It also serves the uninstaller and the sign-in safety
//! net through `--restore`. Once the taskbar is back it also puts back what
//! else Kaleo itself changed: Do Not Disturb and a Scene's wallpaper.

pub use taskbar_guard::QuietCall;
pub use taskbar_guard::settle::{Settle, SettleStep, ShowRetry};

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
    /// Internal, run by the watchdog once the taskbar is back: puts back the
    /// user's own wallpaper after a dock that ended with a Scene's up.
    Wallpaper,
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

/// The command line of [`Command::Wallpaper`].
pub const WALLPAPER_RESTORE: &str = "--wallpaper-restore-after-end";

/// Parses the command line (without the program name).
pub fn parse(args: &[String]) -> Result<Command, UsageError> {
    let flag = args.first().map(String::as_str);
    match (flag, args.len()) {
        (Some("--restore"), 1) => Ok(Command::Restore),
        (Some("--status"), 1) => Ok(Command::Status),
        (Some("--forget-accounts"), 1) => Ok(Command::ForgetAccounts),
        (Some(WALLPAPER_RESTORE), 1) => Ok(Command::Wallpaper),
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

#[cfg(windows)]
mod accounts;
#[cfg(windows)]
mod keys;
#[cfg(windows)]
pub mod run;
#[cfg(windows)]
mod stack;
#[cfg(windows)]
mod wallpaper;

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
            parse(&args(&["--wallpaper-restore-after-end"])),
            Ok(Command::Wallpaper)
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
        assert!(parse(&args(&["--wallpaper-restore-after-end", "now"])).is_err());
        assert!(parse(&args(&["--stack", "42"])).is_err());
        assert!(parse(&args(&["--stack", "42", "4294967296"])).is_err());
    }
}
