//! Hide and restore logic, independent of Windows so it runs in unit tests.

use std::io;

use crate::journal::{Journal, JournalRead, JournalStore};

/// How far Kaleo Dock takes the taskbar out of the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HideMode {
    /// Turn on taskbar auto-hide, so it gives its space to the dock but still
    /// slides in on hover.
    AutoHide,
    /// Auto-hide plus hide the primary taskbar window.
    Full,
}

#[derive(Debug, thiserror::Error)]
pub enum GuardError {
    #[error("the Windows shell is not running (no taskbar window)")]
    ShellUnavailable,
    #[error("the shell call {call} failed")]
    ShellCall { call: &'static str },
    #[error("could not write the restore journal")]
    Journal(#[source] io::Error),
}

/// The Windows taskbar, behind a trait so the guard logic is tested on any OS.
pub trait TaskbarShell {
    fn is_autohide(&self) -> Result<bool, GuardError>;
    fn set_autohide(&self, on: bool) -> Result<(), GuardError>;
    /// Hides the taskbar on the primary monitor only. Secondary taskbars stay,
    /// so other screens keep a way to switch apps until per-screen docks ship.
    fn hide_primary(&self) -> Result<(), GuardError>;
    /// Shows every taskbar window (primary and secondary).
    fn show_all(&self) -> Result<(), GuardError>;
}

/// A last-resort restore that runs at the next sign-in if both the app and the
/// watchdog die (power loss, both killed). Armed while the taskbar is hidden.
pub trait LogonRecovery {
    fn arm(&self) -> io::Result<()>;
    fn disarm(&self) -> io::Result<()>;
}

/// What `hide` did, for logs and diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HideReport {
    pub original_autohide: bool,
    /// False if the sign-in safety net could not be set. The watchdog still
    /// covers crashes, so this is a warning, not a failure.
    pub logon_recovery_armed: bool,
}

/// What `restore` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreReport {
    /// The auto-hide value put back, if a journal asked for one.
    pub autohide_restored_to: Option<bool>,
    pub journal_was_corrupt: bool,
}

pub struct TaskbarGuard<S, R> {
    shell: S,
    journal: JournalStore,
    recovery: R,
}

impl<S: TaskbarShell, R: LogonRecovery> TaskbarGuard<S, R> {
    pub fn new(shell: S, journal: JournalStore, recovery: R) -> Self {
        Self {
            shell,
            journal,
            recovery,
        }
    }

    #[must_use]
    pub fn shell(&self) -> &S {
        &self.shell
    }

    /// Takes the taskbar out of the way. The original state is on disk before
    /// the first change. On error the caller must call [`Self::restore`].
    pub fn hide(&self, mode: HideMode) -> Result<HideReport, GuardError> {
        let original_autohide = self.original_autohide()?;
        self.journal
            .write(&Journal::new(original_autohide))
            .map_err(GuardError::Journal)?;
        let logon_recovery_armed = self.recovery.arm().is_ok();

        if !self.shell.is_autohide()? {
            self.shell.set_autohide(true)?;
        }
        if mode == HideMode::Full {
            self.shell.hide_primary()?;
        }
        Ok(HideReport {
            original_autohide,
            logon_recovery_armed,
        })
    }

    /// Hides the primary taskbar window again after Windows showed it (Start
    /// menu, Explorer restart). Only valid while a journal exists.
    pub fn reassert(&self, mode: HideMode) -> Result<(), GuardError> {
        if !matches!(self.journal.read(), JournalRead::Valid(_)) {
            return Ok(());
        }
        if !self.shell.is_autohide()? {
            self.shell.set_autohide(true)?;
        }
        if mode == HideMode::Full {
            self.shell.hide_primary()?;
        }
        Ok(())
    }

    /// Brings the taskbar back. Safe to call any number of times, from any
    /// process. The journal is only removed once the shell accepted the
    /// change, so a failed restore can be retried later.
    pub fn restore(&self) -> Result<RestoreReport, GuardError> {
        // Visible first: it matters most and must not wait on anything else.
        let shown = self.shell.show_all();

        let (target, journal_was_corrupt) = match self.journal.read() {
            JournalRead::Missing => (None, false),
            JournalRead::Valid(journal) => (Some(journal.original_autohide), false),
            // Unknown original: a pinned, visible taskbar is the safe answer.
            JournalRead::Corrupt => (Some(false), true),
        };
        if let Some(autohide) = target {
            self.shell.set_autohide(autohide)?;
            self.journal.remove().map_err(GuardError::Journal)?;
        }
        shown?;
        // The safety net is only needed while a journal exists.
        let _ = self.recovery.disarm();
        Ok(RestoreReport {
            autohide_restored_to: target,
            journal_was_corrupt,
        })
    }

    /// The user's real auto-hide setting. A journal from an earlier run wins
    /// because the live value may be one we set.
    fn original_autohide(&self) -> Result<bool, GuardError> {
        match self.journal.read() {
            JournalRead::Valid(journal) => Ok(journal.original_autohide),
            JournalRead::Corrupt => Ok(false),
            JournalRead::Missing => self.shell.is_autohide(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    #[derive(Default)]
    struct FakeShell {
        autohide: Cell<bool>,
        primary_visible: Cell<bool>,
        available: Cell<bool>,
        calls: RefCell<Vec<&'static str>>,
    }

    impl FakeShell {
        fn new(autohide: bool) -> Self {
            let shell = Self::default();
            shell.autohide.set(autohide);
            shell.primary_visible.set(true);
            shell.available.set(true);
            shell
        }
        fn check(&self, call: &'static str) -> Result<(), GuardError> {
            self.calls.borrow_mut().push(call);
            if self.available.get() {
                Ok(())
            } else {
                Err(GuardError::ShellUnavailable)
            }
        }
    }

    impl TaskbarShell for &FakeShell {
        fn is_autohide(&self) -> Result<bool, GuardError> {
            self.check("is_autohide")?;
            Ok(self.autohide.get())
        }
        fn set_autohide(&self, on: bool) -> Result<(), GuardError> {
            self.check("set_autohide")?;
            self.autohide.set(on);
            Ok(())
        }
        fn hide_primary(&self) -> Result<(), GuardError> {
            self.check("hide_primary")?;
            self.primary_visible.set(false);
            Ok(())
        }
        fn show_all(&self) -> Result<(), GuardError> {
            self.check("show_all")?;
            self.primary_visible.set(true);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeRecovery {
        armed: Cell<bool>,
        broken: bool,
    }

    impl LogonRecovery for &FakeRecovery {
        fn arm(&self) -> io::Result<()> {
            if self.broken {
                return Err(io::Error::other("registry denied"));
            }
            self.armed.set(true);
            Ok(())
        }
        fn disarm(&self) -> io::Result<()> {
            self.armed.set(false);
            Ok(())
        }
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        journal: JournalStore,
    }

    fn fixture() -> io::Result<Fixture> {
        let dir = tempfile::tempdir()?;
        let journal = JournalStore::in_dir(dir.path());
        Ok(Fixture { _dir: dir, journal })
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn full_hide_then_restore_returns_the_original_state() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);

        let report = guard.hide(HideMode::Full)?;
        assert!(!report.original_autohide);
        assert!(report.logon_recovery_armed);
        assert!(shell.autohide.get());
        assert!(!shell.primary_visible.get());
        assert!(recovery.armed.get());

        let restored = guard.restore()?;
        assert_eq!(restored.autohide_restored_to, Some(false));
        assert!(!shell.autohide.get());
        assert!(shell.primary_visible.get());
        assert!(!recovery.armed.get());
        assert_eq!(fx.journal.read(), JournalRead::Missing);
        Ok(())
    }

    #[test]
    fn autohide_mode_leaves_the_window_alone() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::AutoHide)?;
        assert!(shell.autohide.get());
        assert!(shell.primary_visible.get());
        Ok(())
    }

    #[test]
    fn a_user_who_already_had_autohide_keeps_it() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(true);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        assert!(!shell.calls.borrow().contains(&"set_autohide"));
        guard.restore()?;
        assert!(shell.autohide.get());
        Ok(())
    }

    /// Regression guard for the worst bug this crate can have: after a crash
    /// the live state is ours (auto-hide on), and reading it as "original"
    /// would make auto-hide permanent.
    #[test]
    fn hide_after_a_crash_keeps_the_earlier_journal() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        // Crash: nothing restores. Next start hides again.
        let report = guard.hide(HideMode::Full)?;
        assert!(!report.original_autohide);
        guard.restore()?;
        assert!(!shell.autohide.get());
        Ok(())
    }

    #[test]
    fn restore_is_idempotent_and_safe_without_a_journal() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(true);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        let first = guard.restore()?;
        let second = guard.restore()?;
        assert_eq!(first.autohide_restored_to, None);
        assert_eq!(second.autohide_restored_to, None);
        // Without a journal we never touch the user's auto-hide setting.
        assert!(shell.autohide.get());
        assert!(!shell.calls.borrow().contains(&"set_autohide"));
        Ok(())
    }

    #[test]
    fn corrupt_journal_restores_a_pinned_visible_taskbar() -> TestResult {
        let fx = fixture()?;
        std::fs::write(fx.journal.path(), b"\0\0garbage")?;
        let shell = FakeShell::new(true);
        shell.primary_visible.set(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        let report = guard.restore()?;
        assert!(report.journal_was_corrupt);
        assert!(!shell.autohide.get());
        assert!(shell.primary_visible.get());
        assert_eq!(fx.journal.read(), JournalRead::Missing);
        Ok(())
    }

    #[test]
    fn failed_restore_keeps_the_journal_for_a_retry() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        shell.available.set(false); // Explorer is restarting.
        assert!(guard.restore().is_err());
        assert!(matches!(fx.journal.read(), JournalRead::Valid(_)));
        assert!(recovery.armed.get());
        shell.available.set(true);
        guard.restore()?;
        assert!(!shell.autohide.get());
        assert!(shell.primary_visible.get());
        Ok(())
    }

    #[test]
    fn a_broken_safety_net_does_not_block_hiding() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery {
            broken: true,
            ..FakeRecovery::default()
        };
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        let report = guard.hide(HideMode::Full)?;
        assert!(!report.logon_recovery_armed);
        Ok(())
    }

    #[test]
    fn journal_is_written_before_the_shell_is_touched() -> TestResult {
        let fx = fixture()?;
        // A journal path inside a file cannot be created.
        let blocker = fx.journal.path().with_file_name("blocker");
        std::fs::write(&blocker, b"")?;
        let journal = JournalStore::new(blocker.join("journal.json"));
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, journal, &recovery);
        assert!(matches!(
            guard.hide(HideMode::Full),
            Err(GuardError::Journal(_))
        ));
        assert!(!shell.autohide.get());
        assert!(shell.primary_visible.get());
        Ok(())
    }

    #[test]
    fn reassert_does_nothing_once_restored() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        shell.primary_visible.set(true); // Explorer showed it again.
        guard.reassert(HideMode::Full)?;
        assert!(!shell.primary_visible.get());
        guard.restore()?;
        guard.reassert(HideMode::Full)?;
        assert!(shell.primary_visible.get());
        Ok(())
    }
}
