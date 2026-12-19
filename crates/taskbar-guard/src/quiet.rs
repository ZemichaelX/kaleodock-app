//! Windows' Do Not Disturb, switched from the Control Center and always put
//! back. Same rules as the taskbar:
//!
//! - The user's own setting goes to a journal on disk *before* Kaleo first
//!   changes it, so any process (the app, the watchdog, the sign-in safety
//!   net, the uninstaller) can put it back.
//! - Restoring puts back that exact profile, not just "off": Windows has more
//!   than one quiet profile, and its own first-hour quiet time is one too.
//! - If the user changed it in Windows after Kaleo did, the user's choice
//!   wins and nothing is put back.
//!
//! The route is Windows' own quiet-hours setting, which Windows' Do Not
//! Disturb button uses. It is undocumented (docs/research-system-features.md),
//! so the app checks it at start-up and falls back to Kaleo-only quiet when
//! it is missing.

use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::atomic;

/// Windows' profile with Do Not Disturb off.
pub const UNRESTRICTED: &str = "Microsoft.QuietHoursProfile.Unrestricted";
/// The profile Windows' own Do Not Disturb button turns on: priority
/// notifications and alarms only.
pub const PRIORITY_ONLY: &str = "Microsoft.QuietHoursProfile.PriorityOnly";

/// Whether a profile is a quiet one: anything but Unrestricted (priority
/// only, alarms only, and any profile a later Windows adds).
#[must_use]
pub fn is_quiet(profile: &str) -> bool {
    profile != UNRESTRICTED
}

/// Windows' quiet-hours setting. A seam, so the rules are tested anywhere.
pub trait QuietHours {
    /// The profile now, by name.
    fn profile(&self) -> Result<String, QuietError>;
    /// Sets the profile by name.
    fn set_profile(&self, profile: &str) -> Result<(), QuietError>;
}

impl<T: QuietHours + ?Sized> QuietHours for &T {
    fn profile(&self) -> Result<String, QuietError> {
        (**self).profile()
    }
    fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
        (**self).set_profile(profile)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum QuietError {
    /// The route is missing or refused the call.
    #[error("Windows' quiet-hours setting is unavailable: {0}")]
    Unavailable(String),
    /// Windows took the call but reports another profile afterwards.
    #[error("Windows kept the profile {now}, not {wanted}")]
    DidNotHold { wanted: String, now: String },
    #[error("quiet journal: {0}")]
    Journal(#[source] io::Error),
}

/// Current journal format version.
pub const QUIET_JOURNAL_VERSION: u32 = 1;

/// The user's profile from before Kaleo changed it, and the one Kaleo set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietJournal {
    pub version: u32,
    /// The user's own profile: what every exit puts back.
    pub original: String,
    /// What Kaleo last set. If Windows reports anything else at exit, the
    /// user changed it since, and their choice stays.
    pub set: String,
}

impl QuietJournal {
    #[must_use]
    pub fn new(original: &str, set: &str) -> Self {
        Self {
            version: QUIET_JOURNAL_VERSION,
            original: original.to_owned(),
            set: set.to_owned(),
        }
    }
}

/// Result of reading the journal. A corrupt one still means "Kaleo may have
/// changed it".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietRead {
    Missing,
    Valid(QuietJournal),
    Corrupt,
}

/// The journal file: `<data dir>\quiet-journal.json`.
#[derive(Debug, Clone)]
pub struct QuietStore {
    path: PathBuf,
}

impl QuietStore {
    #[must_use]
    pub fn in_dir(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("quiet-journal.json"),
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn read(&self) -> QuietRead {
        match std::fs::read(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => QuietRead::Missing,
            Err(_) => QuietRead::Corrupt,
            Ok(bytes) => match serde_json::from_slice::<QuietJournal>(&bytes) {
                Ok(journal) if journal.version == QUIET_JOURNAL_VERSION => {
                    QuietRead::Valid(journal)
                }
                _ => QuietRead::Corrupt,
            },
        }
    }

    pub fn write(&self, journal: &QuietJournal) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(journal).map_err(io::Error::other)?;
        atomic::write(&self.path, &bytes)
    }

    /// Deletes the journal. Deleting a missing journal is fine.
    pub fn remove(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// What a restore did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuietRestore {
    /// Kaleo had not changed it.
    Nothing,
    /// The user's profile is back.
    Restored { profile: String },
    /// The user changed it in Windows after Kaleo did; theirs stays.
    LeftToUser { profile: String },
    /// The journal was unreadable. Do Not Disturb was turned off if it was
    /// on in the profile Kaleo sets, so it can't stay on unnoticed.
    Corrupt { turned_off: bool },
}

/// Switches Do Not Disturb and puts the user's setting back.
#[derive(Debug)]
pub struct QuietGuard<Q> {
    hours: Q,
    journal: QuietStore,
}

impl<Q: QuietHours> QuietGuard<Q> {
    pub fn new(hours: Q, journal: QuietStore) -> Self {
        Self { hours, journal }
    }

    /// Whether Do Not Disturb is on now.
    pub fn is_on(&self) -> Result<bool, QuietError> {
        Ok(is_quiet(&self.hours.profile()?))
    }

    /// Turns Do Not Disturb on (Windows' own priority-only profile) or off.
    /// The user's setting is journaled before the first change; once the
    /// user's own profile is back, the journal goes.
    pub fn set(&self, on: bool) -> Result<bool, QuietError> {
        let current = self.hours.profile()?;
        if is_quiet(&current) == on {
            return Ok(false);
        }
        let original = match self.journal.read() {
            // Still what Kaleo set: the journal's original is the user's.
            QuietRead::Valid(journal) if journal.set == current => journal.original,
            // Never changed by Kaleo, or the user changed it since: the
            // profile now is theirs.
            _ => current,
        };
        let target = if on {
            // Back to the user's own quiet profile if they had one.
            if is_quiet(&original) {
                original.clone()
            } else {
                PRIORITY_ONLY.to_owned()
            }
        } else if is_quiet(&original) {
            UNRESTRICTED.to_owned()
        } else {
            original.clone()
        };
        let back_to_original = target == original;
        if !back_to_original {
            self.journal
                .write(&QuietJournal::new(&original, &target))
                .map_err(QuietError::Journal)?;
        }
        self.hours.set_profile(&target)?;
        let now = self.hours.profile()?;
        if now != target {
            return Err(QuietError::DidNotHold {
                wanted: target,
                now,
            });
        }
        if back_to_original {
            self.journal.remove().map_err(QuietError::Journal)?;
        }
        Ok(true)
    }

    /// Puts the user's own profile back if Kaleo changed it. Idempotent. On
    /// an error the journal stays, so the next try still knows the user's
    /// setting.
    pub fn restore(&self) -> Result<QuietRestore, QuietError> {
        let outcome = match self.journal.read() {
            QuietRead::Missing => return Ok(QuietRestore::Nothing),
            QuietRead::Valid(journal) => {
                let current = self.hours.profile()?;
                if current == journal.set {
                    if current != journal.original {
                        self.hours.set_profile(&journal.original)?;
                        let now = self.hours.profile()?;
                        if now != journal.original {
                            return Err(QuietError::DidNotHold {
                                wanted: journal.original,
                                now,
                            });
                        }
                    }
                    QuietRestore::Restored {
                        profile: journal.original,
                    }
                } else {
                    QuietRestore::LeftToUser { profile: current }
                }
            }
            QuietRead::Corrupt => {
                let turned_off = self.hours.profile()? == PRIORITY_ONLY;
                if turned_off {
                    self.hours.set_profile(UNRESTRICTED)?;
                }
                QuietRestore::Corrupt { turned_off }
            }
        };
        self.journal.remove().map_err(QuietError::Journal)?;
        Ok(outcome)
    }
}

/// One call to Windows' quiet-hours setting, made in a short-lived helper
/// process (`kaleo-watchdog --quiet-*`) rather than in the dock.
///
/// Windows serves the setting from a shell process. When a process that has
/// talked to it is killed (End task, a crash), that server can stop
/// answering new callers for minutes. The dock is the process most likely to
/// be killed, so it never talks to the setting itself; the helper always
/// ends normally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietCall {
    /// Puts back a setting an earlier run left changed, then reads.
    Check,
    /// Reads the profile.
    Read,
    /// Switches Do Not Disturb, then reads.
    Set(bool),
    /// Puts back the user's setting if Kaleo changed it.
    Restore,
}

impl QuietCall {
    /// The helper's command line for this call.
    #[must_use]
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::Check => &["--quiet-check"],
            Self::Read => &["--quiet-read"],
            Self::Set(true) => &["--quiet-set", "on"],
            Self::Set(false) => &["--quiet-set", "off"],
            Self::Restore => &["--quiet-restore"],
        }
    }

    /// The call a command line names, if any.
    #[must_use]
    pub fn from_args(args: &[&str]) -> Option<Self> {
        match args {
            ["--quiet-check"] => Some(Self::Check),
            ["--quiet-read"] => Some(Self::Read),
            ["--quiet-set", "on"] => Some(Self::Set(true)),
            ["--quiet-set", "off"] => Some(Self::Set(false)),
            ["--quiet-restore"] => Some(Self::Restore),
            _ => None,
        }
    }
}

/// What a [`QuietCall`] found, printed by the helper as one line of JSON.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietAnswer {
    /// What putting back did, when it did something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored: Option<String>,
    /// Why putting back failed. The journal stays for the next try.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_error: Option<String>,
    /// Why a switch failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_error: Option<String>,
    /// Windows' profile after the call; none when it didn't answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Why the profile couldn't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_error: Option<String>,
    /// The call changed Windows' setting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
}

impl QuietAnswer {
    /// Runs `call` in a helper (`exe`, the watchdog) and waits up to `wait`
    /// for its answer line. A helper that takes longer is left to finish on
    /// its own, never stopped: a caller that goes away during a change is
    /// what makes Windows' server keep new callers waiting for minutes.
    pub fn ask(exe: &Path, call: QuietCall, wait: Duration) -> Result<Self, String> {
        let mut child = Command::new(exe)
            .args(call.args())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("no helper: {err}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "no pipe from the helper".to_owned())?;
        let (done, answered) = mpsc::channel();
        std::thread::Builder::new()
            .name("quiet-helper".into())
            .spawn(move || {
                let mut line = String::new();
                let read = BufReader::new(stdout).read_line(&mut line);
                let _ = done.send(read.map(|_| line));
                // After a change the helper stays a few seconds more (see
                // the watchdog's `quiet_call`); the answer doesn't wait.
                let _ = child.wait();
            })
            .map_err(|err| format!("no thread to wait on the helper: {err}"))?;
        let line = answered
            .recv_timeout(wait)
            .map_err(|_| format!("no answer in {} s", wait.as_secs()))?
            .map_err(|err| format!("the helper failed: {err}"))?;
        serde_json::from_str(line.trim())
            .map_err(|err| format!("the helper ended without an answer: {err}"))
    }

    /// Makes the call.
    pub fn of<Q: QuietHours>(guard: &QuietGuard<Q>, call: QuietCall) -> Self {
        let mut answer = Self::default();
        if matches!(call, QuietCall::Check | QuietCall::Restore) {
            match guard.restore() {
                Ok(QuietRestore::Nothing) => {}
                Ok(done) => {
                    answer.changed = matches!(
                        done,
                        QuietRestore::Restored { .. } | QuietRestore::Corrupt { turned_off: true }
                    );
                    answer.restored = Some(format!("{done:?}"));
                }
                Err(err) => answer.restore_error = Some(err.to_string()),
            }
        }
        if let QuietCall::Set(on) = call {
            match guard.set(on) {
                Ok(changed) => answer.changed |= changed,
                Err(err) => answer.set_error = Some(err.to_string()),
            }
        }
        if call != QuietCall::Restore {
            match guard.hours.profile() {
                Ok(profile) => answer.profile = Some(profile),
                Err(err) => answer.read_error = Some(err.to_string()),
            }
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    const ALARMS_ONLY: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";

    /// Windows' setting, in memory.
    struct FakeHours {
        profile: RefCell<String>,
        sets: Cell<u32>,
        broken: Cell<bool>,
        /// Windows ignores sets.
        stuck: Cell<bool>,
    }

    impl FakeHours {
        fn new(profile: &str) -> Self {
            Self {
                profile: RefCell::new(profile.to_owned()),
                sets: Cell::new(0),
                broken: Cell::new(false),
                stuck: Cell::new(false),
            }
        }
        fn now(&self) -> String {
            self.profile.borrow().clone()
        }
        /// The user changes it in Windows.
        fn user_sets(&self, profile: &str) {
            *self.profile.borrow_mut() = profile.to_owned();
        }
    }

    impl QuietHours for FakeHours {
        fn profile(&self) -> Result<String, QuietError> {
            if self.broken.get() {
                return Err(QuietError::Unavailable("gone".to_owned()));
            }
            Ok(self.now())
        }
        fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
            if self.broken.get() {
                return Err(QuietError::Unavailable("gone".to_owned()));
            }
            self.sets.set(self.sets.get() + 1);
            if !self.stuck.get() {
                *self.profile.borrow_mut() = profile.to_owned();
            }
            Ok(())
        }
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn store() -> io::Result<(tempfile::TempDir, QuietStore)> {
        let dir = tempfile::tempdir()?;
        let store = QuietStore::in_dir(dir.path());
        Ok((dir, store))
    }

    #[test]
    fn on_then_exit_puts_the_users_setting_back() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true)?;
        assert_eq!(hours.now(), PRIORITY_ONLY);
        assert_eq!(
            journal.read(),
            QuietRead::Valid(QuietJournal::new(UNRESTRICTED, PRIORITY_ONLY))
        );
        // A crash here; the watchdog restores.
        let restore = QuietGuard::new(&hours, journal.clone()).restore()?;
        assert_eq!(
            restore,
            QuietRestore::Restored {
                profile: UNRESTRICTED.to_owned()
            }
        );
        assert_eq!(hours.now(), UNRESTRICTED);
        assert_eq!(journal.read(), QuietRead::Missing);
        // Idempotent.
        assert_eq!(guard.restore()?, QuietRestore::Nothing);
        Ok(())
    }

    #[test]
    fn the_exact_profile_comes_back_not_just_off() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(ALARMS_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(false)?;
        assert_eq!(hours.now(), UNRESTRICTED);
        guard.restore()?;
        assert_eq!(hours.now(), ALARMS_ONLY);
        Ok(())
    }

    #[test]
    fn switching_back_to_the_users_setting_drops_the_journal() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(ALARMS_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(false)?;
        guard.set(true)?;
        // On again is the user's own alarms-only, not priority-only.
        assert_eq!(hours.now(), ALARMS_ONLY);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_change_the_user_made_in_windows_is_kept() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true)?;
        hours.user_sets(ALARMS_ONLY);
        let sets = hours.sets.get();
        assert_eq!(
            guard.restore()?,
            QuietRestore::LeftToUser {
                profile: ALARMS_ONLY.to_owned()
            }
        );
        assert_eq!(hours.now(), ALARMS_ONLY);
        assert_eq!(hours.sets.get(), sets);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn after_the_user_takes_over_their_setting_is_the_new_original() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true)?;
        hours.user_sets(UNRESTRICTED);
        guard.set(true)?;
        hours.user_sets(ALARMS_ONLY);
        guard.set(false)?;
        assert_eq!(
            journal.read(),
            QuietRead::Valid(QuietJournal::new(ALARMS_ONLY, UNRESTRICTED))
        );
        guard.restore()?;
        assert_eq!(hours.now(), ALARMS_ONLY);
        Ok(())
    }

    #[test]
    fn nothing_is_journaled_when_nothing_changes() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(PRIORITY_ONLY);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true)?;
        assert_eq!(hours.sets.get(), 0);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_failed_restore_keeps_the_journal() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        let guard = QuietGuard::new(&hours, journal.clone());
        guard.set(true)?;
        hours.broken.set(true);
        assert!(guard.restore().is_err());
        assert!(matches!(journal.read(), QuietRead::Valid(_)));
        hours.broken.set(false);
        hours.stuck.set(true);
        assert!(matches!(
            guard.restore(),
            Err(QuietError::DidNotHold { .. })
        ));
        assert!(matches!(journal.read(), QuietRead::Valid(_)));
        hours.stuck.set(false);
        guard.restore()?;
        assert_eq!(hours.now(), UNRESTRICTED);
        Ok(())
    }

    #[test]
    fn a_switch_windows_ignores_is_an_error() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        hours.stuck.set(true);
        let guard = QuietGuard::new(&hours, journal);
        assert!(matches!(
            guard.set(true),
            Err(QuietError::DidNotHold { .. })
        ));
        // The journal says Kaleo set priority-only, Windows says otherwise:
        // a restore leaves it alone.
        assert_eq!(
            guard.restore()?,
            QuietRestore::LeftToUser {
                profile: UNRESTRICTED.to_owned()
            }
        );
        Ok(())
    }

    #[test]
    fn a_corrupt_journal_turns_kaleos_profile_off() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(PRIORITY_ONLY);
        std::fs::write(journal.path(), b"{not json")?;
        let guard = QuietGuard::new(&hours, journal.clone());
        assert_eq!(guard.restore()?, QuietRestore::Corrupt { turned_off: true });
        assert_eq!(hours.now(), UNRESTRICTED);
        // A profile Kaleo never sets stays.
        hours.user_sets(ALARMS_ONLY);
        std::fs::write(journal.path(), br#"{"version":7}"#)?;
        assert_eq!(
            guard.restore()?,
            QuietRestore::Corrupt { turned_off: false }
        );
        assert_eq!(hours.now(), ALARMS_ONLY);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_call_round_trips_its_command_line() {
        for call in [
            QuietCall::Check,
            QuietCall::Read,
            QuietCall::Set(true),
            QuietCall::Set(false),
            QuietCall::Restore,
        ] {
            assert_eq!(QuietCall::from_args(call.args()), Some(call));
        }
        assert_eq!(QuietCall::from_args(&["--quiet-set", "maybe"]), None);
        assert_eq!(QuietCall::from_args(&["--quiet-read", "extra"]), None);
    }

    #[test]
    fn a_check_puts_back_then_reads() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&QuietJournal::new(UNRESTRICTED, PRIORITY_ONLY))?;
        let guard = QuietGuard::new(FakeHours::new(PRIORITY_ONLY), journal.clone());
        let answer = QuietAnswer::of(&guard, QuietCall::Check);
        assert_eq!(answer.profile.as_deref(), Some(UNRESTRICTED));
        assert!(answer.restored.is_some());
        assert!(answer.changed);
        assert_eq!(journal.read(), QuietRead::Missing);
        Ok(())
    }

    #[test]
    fn a_read_never_puts_back() -> TestResult {
        let (_dir, journal) = store()?;
        journal.write(&QuietJournal::new(UNRESTRICTED, PRIORITY_ONLY))?;
        let guard = QuietGuard::new(FakeHours::new(PRIORITY_ONLY), journal.clone());
        let answer = QuietAnswer::of(&guard, QuietCall::Read);
        assert_eq!(answer.profile.as_deref(), Some(PRIORITY_ONLY));
        assert_eq!(answer.restored, None);
        assert!(!answer.changed);
        assert!(matches!(journal.read(), QuietRead::Valid(_)));
        Ok(())
    }

    #[test]
    fn a_set_switches_and_reads_back() -> TestResult {
        let (_dir, journal) = store()?;
        let guard = QuietGuard::new(FakeHours::new(UNRESTRICTED), journal);
        let answer = QuietAnswer::of(&guard, QuietCall::Set(true));
        assert_eq!(answer.profile.as_deref(), Some(PRIORITY_ONLY));
        assert_eq!(answer.set_error, None);
        assert!(answer.changed);
        let line = serde_json::to_string(&answer)?;
        assert_eq!(serde_json::from_str::<QuietAnswer>(&line)?, answer);
        Ok(())
    }

    #[test]
    fn a_set_to_what_it_already_is_changes_nothing() -> TestResult {
        let (_dir, journal) = store()?;
        let guard = QuietGuard::new(FakeHours::new(PRIORITY_ONLY), journal);
        let answer = QuietAnswer::of(&guard, QuietCall::Set(true));
        assert_eq!(answer.set_error, None);
        assert!(!answer.changed);
        assert!(!serde_json::to_string(&answer)?.contains("changed"));
        Ok(())
    }

    #[test]
    fn a_missing_route_says_why_and_survives_the_trip() -> TestResult {
        let (_dir, journal) = store()?;
        let hours = FakeHours::new(UNRESTRICTED);
        hours.broken.set(true);
        let guard = QuietGuard::new(hours, journal);
        let answer = QuietAnswer::of(&guard, QuietCall::Set(true));
        assert!(answer.set_error.is_some());
        assert_eq!(answer.profile, None);
        assert!(answer.read_error.is_some());
        let line = serde_json::to_string(&answer)?;
        assert_eq!(serde_json::from_str::<QuietAnswer>(&line)?, answer);
        Ok(())
    }

    #[test]
    fn a_restore_does_not_read() -> TestResult {
        let (_dir, journal) = store()?;
        let guard = QuietGuard::new(FakeHours::new(UNRESTRICTED), journal);
        assert_eq!(
            QuietAnswer::of(&guard, QuietCall::Restore),
            QuietAnswer::default()
        );
        Ok(())
    }

    #[test]
    fn a_missing_helper_is_an_error_not_a_wait() {
        let missing = Path::new("no-such-kaleo-helper-anywhere");
        let asked = QuietAnswer::ask(missing, QuietCall::Read, Duration::from_secs(5));
        assert!(asked.is_err_and(|err| err.starts_with("no helper")));
    }
}
