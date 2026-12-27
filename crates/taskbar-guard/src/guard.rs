//! Hide and restore logic, independent of Windows so it runs in unit tests.

use std::io;
use std::time::{Duration, Instant};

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
    #[error("the taskbar is not on screen yet")]
    NotShown,
    /// The journal is there but couldn't be read for
    /// [`crate::journal::READ_WITHIN`]. Nothing is decided from it: a
    /// restore has shown the taskbar and left auto-hide as it is, and the
    /// journal and the sign-in safety net stay for the next try (KD-080).
    #[error("the restore journal is there but can't be read")]
    JournalUnreadable,
}

/// The Windows taskbar, behind a trait so the guard logic is tested on any OS.
pub trait TaskbarShell {
    /// Auto-hide as Explorer has it right now.
    fn is_autohide(&self) -> Result<bool, GuardError>;
    /// Changes auto-hide in Explorer, for this session.
    fn set_autohide(&self, on: bool) -> Result<(), GuardError>;
    /// Auto-hide as Windows saved it for the user, where Explorer reads it
    /// back from (at sign-in, or when it reloads its settings). `None` if it
    /// can't be read.
    fn saved_autohide(&self) -> Option<bool>;
    /// Saves auto-hide where Windows keeps it. Only ever used to put the
    /// user's own setting back.
    fn save_autohide(&self, on: bool) -> Result<(), GuardError>;
    /// Hides the taskbar on the primary monitor only. Secondary taskbars stay,
    /// so other screens keep a way to switch apps until per-screen docks ship.
    fn hide_primary(&self) -> Result<(), GuardError>;
    /// Shows every taskbar window (primary and secondary). Only asks:
    /// Explorer shows them when it gets to it.
    fn show_all(&self) -> Result<(), GuardError>;
    /// Whether the primary taskbar window is visible now; `None` without
    /// one (Explorer isn't running).
    fn primary_visible(&self) -> Option<bool>;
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
    /// Whether the original came from an earlier session's journal (it is
    /// carried forward until a restore has been verified).
    pub original_from_journal: bool,
    /// Auto-hide as Windows had it saved when we started, for diagnostics.
    pub saved_autohide: Option<bool>,
    /// False if the sign-in safety net could not be set. The watchdog still
    /// covers crashes, so this is a warning, not a failure.
    pub logon_recovery_armed: bool,
    /// How long each step took, in ms from the start of the hide.
    pub steps: HideSteps,
}

/// When each step of a hide was done, in ms from its start (KD-532).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HideSteps {
    /// The journal written and the sign-in safety net set.
    pub ready_ms: u64,
    /// The taskbar's window asked to hide (posted, not yet done by Explorer).
    pub hide_asked_ms: u64,
    /// Auto-hide on, as Explorer has said.
    pub autohide_ms: u64,
}

fn ms_since(began: Instant) -> u64 {
    u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// What `restore` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreReport {
    /// The auto-hide value put back, if a journal asked for one. The journal
    /// then stays, marked restored, until [`TaskbarGuard::verify`] has seen
    /// Windows keep it and [`TaskbarGuard::finish`] removes it.
    pub autohide_restored_to: Option<bool>,
    pub journal_was_corrupt: bool,
    /// Whether the taskbar was seen on screen before `restore` returned.
    pub shown: Shown,
}

/// Whether the taskbar came back on screen within [`SHOW_WITHIN`] of the
/// restore starting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Seen visible `ms` after the restore began; the show was asked for
    /// again `asked_again` times.
    Visible { ms: u64, asked_again: u32 },
    /// Still not visible when the wait ran out.
    NotVisible { asked_again: u32 },
    /// No taskbar window to look at (Explorer isn't running): it comes back
    /// with Explorer.
    NoTaskbar,
}

/// How long a restore waits to see the taskbar on screen, from its start.
/// Inside the 3 s the app's end gives the restore, so a hung Explorer
/// can't hold a quit.
pub const SHOW_WITHIN: Duration = Duration::from_secs(2);

/// How long a restore waits for Explorer to act on its show before it asks
/// again. A show is only posted to Explorer: on CI the app once ended 60 ms
/// after asking, with the taskbar still hidden.
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(100);

/// How often a restore looks.
const LOOK_EVERY: Duration = Duration::from_millis(10);

/// What [`TaskbarGuard::verify`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verify {
    /// No journal: nothing was changed, or the restore was already verified.
    Clean,
    /// The journal is a hide, not a restore: a dock is running, or ended
    /// without restoring. Restore first.
    Hidden,
    /// Explorer and the saved setting both have the user's value.
    Held { autohide: bool },
    /// Windows changed it back, so it was set again.
    Reapplied {
        want: bool,
        live: bool,
        saved: Option<bool>,
    },
    /// The primary taskbar is not on screen (or there is no taskbar window
    /// yet), so the show was asked for again. Not verified.
    NotShown,
    /// The journal is there but can't be read just now. Not verified: try
    /// again later, and change nothing meanwhile.
    Unreadable,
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

    /// Whether the user's own taskbar hides itself: an earlier session's
    /// journal if there is one, else Windows now. `None` when unknown.
    #[must_use]
    pub fn user_autohide(&self) -> Option<bool> {
        self.original_autohide().ok().map(|(autohide, _)| autohide)
    }

    /// Takes the taskbar out of the way. The original state is on disk before
    /// the first change. On error the caller must call [`Self::restore`].
    pub fn hide(&self, mode: HideMode) -> Result<HideReport, GuardError> {
        let began = Instant::now();
        let (original_autohide, original_from_journal) = self.original_autohide()?;
        let saved_autohide = self.shell.saved_autohide();
        self.journal
            .write(&Journal::new(original_autohide))
            .map_err(GuardError::Journal)?;
        let logon_recovery_armed = self.recovery.arm().is_ok();
        let ready_ms = ms_since(began);

        // Asked first, so it leaves the screen as soon as Explorer gets to
        // it: asked only after auto-hide, it waited behind Explorer's own
        // work on that setting, and stood under the dock for up to 0.85 s
        // more (KD-532). The journal is already written: whatever ends the
        // app from here, the watchdog shows it again.
        if mode == HideMode::Full {
            self.shell.hide_primary()?;
        }
        let hide_asked_ms = ms_since(began);
        if !self.shell.is_autohide()? {
            self.shell.set_autohide(true)?;
        }
        let autohide_ms = ms_since(began);
        // And once more after it, as before: should Explorer show its
        // taskbar again for the change of setting, it goes again.
        if mode == HideMode::Full {
            self.shell.hide_primary()?;
        }
        Ok(HideReport {
            original_autohide,
            original_from_journal,
            saved_autohide,
            logon_recovery_armed,
            steps: HideSteps {
                ready_ms,
                hide_asked_ms,
                autohide_ms,
            },
        })
    }

    /// Hides the primary taskbar window again after Windows showed it (Start
    /// menu, Explorer restart). Only while a hide is in progress, never once
    /// the taskbar was given back.
    pub fn reassert(&self, mode: HideMode) -> Result<(), GuardError> {
        if !matches!(self.journal.read(), JournalRead::Valid(journal) if !journal.restored) {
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
    /// process. Auto-hide is put back both in Explorer and where Windows
    /// saves it. The journal is kept, marked restored, until [`Self::verify`]
    /// has seen the setting hold; a failed restore can be retried later.
    pub fn restore(&self) -> Result<RestoreReport, GuardError> {
        let begun = Instant::now();
        // Visible first: it matters most and must not wait on anything else.
        // It is judged before auto-hide is put back, because that call
        // (`ABM_SETSTATE`) waits on Explorer for as long as Explorer doesn't
        // answer: judged after it, a frozen Explorer's taskbar was counted
        // seen the moment Explorer woke (9,666 ms in, on a runner), and the
        // watchdog never knew it had not been on screen.
        let asked = self.shell.show_all();
        let seen = asked.is_ok().then(|| self.wait_shown(begun));
        let found = self.journal.read_patiently();
        let target = match found {
            JournalRead::Missing | JournalRead::Unreadable => None,
            JournalRead::Valid(journal) => Some(journal.original_autohide),
            // Read and broken: unknown original, so a pinned, visible
            // taskbar is the safe answer. Not for one that can't be read:
            // it may only be held for a moment, and turning auto-hide off
            // would undo the user's own setting for good (KD-080).
            JournalRead::Corrupt => Some(false),
        };
        if let Some(autohide) = target {
            self.apply(autohide)?;
            self.journal
                .write(&Journal::restored(autohide))
                .map_err(GuardError::Journal)?;
        }
        asked?;
        if found == JournalRead::Unreadable {
            // Shown; auto-hide, the journal and the safety net untouched.
            // The watchdog tries again until the journal can be read.
            return Err(GuardError::JournalUnreadable);
        }
        let shown = seen.unwrap_or(Shown::NoTaskbar);
        if found == JournalRead::Missing && matches!(shown, Shown::Visible { .. }) {
            // The safety net is only needed while a journal exists, or while
            // the taskbar has not been seen on screen.
            let _ = self.recovery.disarm();
        }
        Ok(RestoreReport {
            autohide_restored_to: target,
            journal_was_corrupt: found == JournalRead::Corrupt,
            shown,
        })
    }

    /// Before a restore that wasn't verified ends: the sign-in safety net is
    /// armed again while a journal is left or the taskbar isn't seen.
    /// Windows deletes a `RunOnce` value before it runs it, so a sign-in
    /// restore that failed would otherwise leave none.
    ///
    /// # Errors
    /// When the safety net can't be written.
    pub fn keep_net(&self) -> io::Result<()> {
        if self.journal.read() == JournalRead::Missing && self.shell.primary_visible() == Some(true)
        {
            return Ok(());
        }
        self.recovery.arm()
    }

    /// After a restore that did not see the taskbar: whether it is on
    /// screen now. If it is not, the show is asked for again. If it is and
    /// there is no journal, the sign-in safety net goes, as in `restore`.
    pub fn seen_now(&self) -> bool {
        if self.shell.primary_visible() == Some(true) {
            if self.journal.read() == JournalRead::Missing {
                let _ = self.recovery.disarm();
            }
            return true;
        }
        let _ = self.shell.show_all();
        false
    }

    /// Waits, until [`SHOW_WITHIN`] after `begun`, to see the primary
    /// taskbar on screen, asking Explorer again every
    /// [`ASK_AGAIN_AFTER`] it isn't.
    fn wait_shown(&self, begun: Instant) -> Shown {
        let mut asked = Instant::now();
        let mut asked_again = 0;
        loop {
            match self.shell.primary_visible() {
                None => return Shown::NoTaskbar,
                Some(true) => {
                    let ms = u64::try_from(begun.elapsed().as_millis()).unwrap_or(u64::MAX);
                    return Shown::Visible { ms, asked_again };
                }
                Some(false) => {}
            }
            if begun.elapsed() >= SHOW_WITHIN {
                return Shown::NotVisible { asked_again };
            }
            if asked.elapsed() >= ASK_AGAIN_AFTER {
                let _ = self.shell.show_all();
                asked = Instant::now();
                asked_again += 1;
            }
            std::thread::sleep(LOOK_EVERY);
        }
    }

    /// Checks, some time after a restore, that Windows kept the user's
    /// auto-hide setting, in Explorer and saved. If not, sets it again.
    pub fn verify(&self) -> Result<Verify, GuardError> {
        let want = match self.journal.read_patiently() {
            JournalRead::Missing => return Ok(Verify::Clean),
            JournalRead::Unreadable => return Ok(Verify::Unreadable),
            JournalRead::Valid(journal) if journal.restored => journal.original_autohide,
            JournalRead::Valid(_) | JournalRead::Corrupt => return Ok(Verify::Hidden),
        };
        // Auto-hide holding is not enough: the taskbar must be seen too.
        if self.shell.primary_visible() != Some(true) {
            let _ = self.shell.show_all();
            return Ok(Verify::NotShown);
        }
        let live = self.shell.is_autohide()?;
        let saved = self.shell.saved_autohide();
        if live == want && saved.is_none_or(|saved| saved == want) {
            return Ok(Verify::Held { autohide: want });
        }
        self.apply(want)?;
        Ok(Verify::Reapplied { want, live, saved })
    }

    /// Ends a verified restore: the journal and the sign-in safety net go.
    /// Does nothing unless the journal is a restore, and refuses
    /// ([`GuardError::NotShown`]) while the primary taskbar is not on screen.
    pub fn finish(&self) -> Result<(), GuardError> {
        if matches!(self.journal.read(), JournalRead::Valid(journal) if journal.restored) {
            if self.shell.primary_visible() != Some(true) {
                return Err(GuardError::NotShown);
            }
            // The safety net goes first: once the journal is gone, anyone
            // looking sees a finished restore.
            let _ = self.recovery.disarm();
            self.journal.remove().map_err(GuardError::Journal)?;
        }
        Ok(())
    }

    /// Puts auto-hide back in Explorer, then where Windows saves it, if the
    /// saved value differs.
    fn apply(&self, autohide: bool) -> Result<(), GuardError> {
        self.shell.set_autohide(autohide)?;
        if self
            .shell
            .saved_autohide()
            .is_some_and(|saved| saved != autohide)
        {
            self.shell.save_autohide(autohide)?;
        }
        Ok(())
    }

    /// The user's real auto-hide setting, and whether it came from a journal.
    /// A journal from an earlier session wins, restored or not, because the
    /// live value may be one we set, or one Windows changed after we gave it
    /// back. It is carried forward until a restore has been verified.
    /// A journal that can't be read refuses the hide: the live value may be
    /// one an earlier run set, and recording it would make it the user's.
    fn original_autohide(&self) -> Result<(bool, bool), GuardError> {
        match self.journal.read_patiently() {
            JournalRead::Valid(journal) => Ok((journal.original_autohide, true)),
            JournalRead::Corrupt => Ok((false, true)),
            JournalRead::Missing => Ok((self.shell.is_autohide()?, false)),
            JournalRead::Unreadable => Err(GuardError::JournalUnreadable),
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
        saved: Cell<Option<bool>>,
        primary_visible: Cell<bool>,
        available: Cell<bool>,
        /// How many shows Explorer drops before it acts on one.
        late_shows: Cell<u32>,
        /// Explorer frozen: the auto-hide call waits until it wakes, and
        /// then it acts on the shows it was sent.
        frozen_until_setstate: Cell<bool>,
        calls: RefCell<Vec<&'static str>>,
    }

    impl FakeShell {
        fn new(autohide: bool) -> Self {
            let shell = Self::default();
            shell.autohide.set(autohide);
            shell.saved.set(Some(autohide));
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
            if self.frozen_until_setstate.take() {
                self.late_shows.set(0);
                self.primary_visible.set(true);
            }
            self.autohide.set(on);
            Ok(())
        }
        fn saved_autohide(&self) -> Option<bool> {
            self.saved.get()
        }
        fn save_autohide(&self, on: bool) -> Result<(), GuardError> {
            self.check("save_autohide")?;
            self.saved.set(Some(on));
            Ok(())
        }
        fn hide_primary(&self) -> Result<(), GuardError> {
            self.check("hide_primary")?;
            self.primary_visible.set(false);
            Ok(())
        }
        fn show_all(&self) -> Result<(), GuardError> {
            self.check("show_all")?;
            if self.late_shows.get() > 0 {
                // Explorer hasn't got to this one.
                self.late_shows.set(self.late_shows.get() - 1);
            } else {
                self.primary_visible.set(true);
            }
            Ok(())
        }
        fn primary_visible(&self) -> Option<bool> {
            self.available.get().then(|| self.primary_visible.get())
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

    /// Asked to hide before auto-hide, so the taskbar doesn't wait under the
    /// dock for Explorer's work on that setting; and once more after it
    /// (KD-532). The journal is written before either.
    #[test]
    fn a_full_hide_asks_the_taskbar_to_go_before_auto_hide_and_after() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);

        let report = guard.hide(HideMode::Full)?;
        let calls = shell.calls.borrow().clone();
        let first_hide = calls.iter().position(|call| *call == "hide_primary");
        let autohide = calls.iter().position(|call| *call == "set_autohide");
        let last_hide = calls.iter().rposition(|call| *call == "hide_primary");
        assert!(first_hide < autohide, "{calls:?}");
        assert!(autohide < last_hide, "{calls:?}");
        assert!(
            matches!(fx.journal.read(), JournalRead::Valid(journal) if !journal.original_autohide)
        );
        assert!(report.steps.ready_ms <= report.steps.hide_asked_ms);
        assert!(report.steps.hide_asked_ms <= report.steps.autohide_ms);
        assert!(!shell.primary_visible.get());
        Ok(())
    }

    /// Auto-hide alone asks nothing of the taskbar's window.
    #[test]
    fn an_auto_hide_hide_leaves_the_window_alone() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);

        guard.hide(HideMode::AutoHide)?;
        assert!(!shell.calls.borrow().contains(&"hide_primary"));
        assert!(shell.autohide.get());
        Ok(())
    }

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
        // Given back, not yet verified: the journal and safety net stay.
        assert_eq!(
            fx.journal.read(),
            JournalRead::Valid(Journal::restored(false))
        );
        assert!(recovery.armed.get());

        assert_eq!(guard.verify()?, Verify::Held { autohide: false });
        guard.finish()?;
        assert!(!recovery.armed.get());
        assert_eq!(fx.journal.read(), JournalRead::Missing);
        assert_eq!(guard.verify()?, Verify::Clean);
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
    fn restore_waits_to_see_the_taskbar_and_asks_again() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        // Explorer drops the first two shows: the restore asks again, and
        // returns only once the taskbar is on screen.
        shell.late_shows.set(2);
        let report = guard.restore()?;
        assert!(shell.primary_visible.get());
        assert!(
            matches!(report.shown, Shown::Visible { asked_again: 2, ms } if ms >= 200),
            "{:?}",
            report.shown
        );
        Ok(())
    }

    /// Explorer frozen: the auto-hide call waits until it wakes. The
    /// taskbar is judged before that call, so the restore knows it was not
    /// on screen, and doesn't count it seen once Explorer wakes.
    #[test]
    fn a_frozen_explorer_is_judged_before_the_auto_hide_call_waits() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        shell.late_shows.set(u32::MAX);
        shell.frozen_until_setstate.set(true);
        let report = guard.restore()?;
        assert!(
            matches!(report.shown, Shown::NotVisible { .. }),
            "{:?}",
            report.shown
        );
        assert!(shell.primary_visible.get());
        assert!(!shell.autohide.get());
        Ok(())
    }

    #[test]
    fn a_restore_the_taskbar_never_answers_says_so_in_time() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        shell.late_shows.set(u32::MAX);
        let begun = Instant::now();
        let report = guard.restore()?;
        assert!(begun.elapsed() < SHOW_WITHIN + Duration::from_millis(500));
        assert!(matches!(report.shown, Shown::NotVisible { asked_again } if asked_again >= 10));
        // The rest of the restore still happened.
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
        assert_eq!(shell.saved.get(), Some(false));
        assert!(shell.primary_visible.get());
        assert_eq!(
            fx.journal.read(),
            JournalRead::Valid(Journal::restored(false))
        );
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
        // Windows reads that path as missing, and the write fails; Linux
        // says it can't be read, and the hide stops there. Either way the
        // shell is untouched.
        assert!(matches!(
            guard.hide(HideMode::Full),
            Err(GuardError::Journal(_) | GuardError::JournalUnreadable)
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

    /// The owner's bug: auto-hide was on, the restore put it back, Windows
    /// turned it off again afterwards, and the next start saved "off" as the
    /// original. Windows' saved value had stayed off.
    #[test]
    fn a_setting_windows_changes_back_is_set_again_and_saved() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(true);
        shell.saved.set(Some(false)); // Explorer's saved copy is stale.
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        let report = guard.hide(HideMode::Full)?;
        assert!(report.original_autohide);
        assert_eq!(report.saved_autohide, Some(false));
        guard.restore()?;
        assert!(shell.autohide.get());
        assert_eq!(
            shell.saved.get(),
            Some(true),
            "saved where Windows reads it back"
        );

        // Windows changes it back anyway.
        shell.autohide.set(false);
        assert_eq!(
            guard.verify()?,
            Verify::Reapplied {
                want: true,
                live: false,
                saved: Some(true)
            }
        );
        assert!(shell.autohide.get());
        assert_eq!(guard.verify()?, Verify::Held { autohide: true });
        Ok(())
    }

    #[test]
    fn the_next_start_carries_the_original_until_a_verified_restore() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(true);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        guard.restore()?;
        // Windows turns it off before the restore was verified, and the dock
        // starts again: the live "off" must not become the original.
        shell.autohide.set(false);
        shell.saved.set(Some(false));
        let report = guard.hide(HideMode::Full)?;
        assert!(report.original_autohide);
        assert!(report.original_from_journal);
        guard.restore()?;
        assert_eq!(guard.verify()?, Verify::Held { autohide: true });
        guard.finish()?;
        assert_eq!(fx.journal.read(), JournalRead::Missing);
        // Only now does a start read the live value again.
        shell.autohide.set(false);
        shell.saved.set(Some(false));
        let report = guard.hide(HideMode::Full)?;
        assert!(!report.original_autohide);
        assert!(!report.original_from_journal);
        Ok(())
    }

    #[test]
    fn verify_and_finish_leave_a_hide_in_progress_alone() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        assert_eq!(guard.verify()?, Verify::Hidden);
        guard.finish()?;
        assert_eq!(fx.journal.read(), JournalRead::Valid(Journal::new(false)));
        assert!(recovery.armed.get());
        assert!(
            shell.autohide.get(),
            "verify never undoes a running dock's hide"
        );
        Ok(())
    }

    /// Explorer that never shows the taskbar again, however often it is
    /// asked: nothing may count the restore as done.
    #[test]
    fn a_taskbar_never_seen_keeps_the_journal_and_the_safety_net() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        shell.late_shows.set(u32::MAX);
        let report = guard.restore()?;
        assert!(matches!(report.shown, Shown::NotVisible { .. }));
        assert!(!shell.autohide.get(), "auto-hide is put back all the same");
        for _ in 0..20 {
            assert!(!guard.seen_now());
            assert_eq!(guard.verify()?, Verify::NotShown);
        }
        assert!(matches!(guard.finish(), Err(GuardError::NotShown)));
        assert_eq!(
            fx.journal.read(),
            JournalRead::Valid(Journal::restored(false))
        );
        assert!(recovery.armed.get(), "the sign-in safety net stays");
        // A second restore, with no journal left to read, keeps it too.
        fx.journal.remove()?;
        guard.restore()?;
        assert!(recovery.armed.get());
        // Once Explorer shows it, the restore can finish.
        shell.late_shows.set(0);
        assert!(!guard.seen_now(), "this look asks; Explorer acts on it");
        assert!(guard.seen_now());
        assert!(!recovery.armed.get());
        Ok(())
    }

    #[test]
    fn a_sign_in_restore_that_isnt_verified_arms_the_net_again() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        // Windows deletes the RunOnce value before it runs it.
        recovery.armed.set(false);
        shell.late_shows.set(u32::MAX);
        guard.restore()?;
        guard.keep_net()?;
        assert!(recovery.armed.get(), "not seen: the net is back");
        // Seen, but the journal is left (not verified yet): armed too.
        shell.late_shows.set(0);
        assert!(!guard.seen_now());
        recovery.armed.set(false);
        guard.keep_net()?;
        assert!(recovery.armed.get(), "a journal is left: the net is back");
        // Seen with no journal: nothing to keep.
        fx.journal.remove()?;
        recovery.armed.set(false);
        guard.keep_net()?;
        assert!(!recovery.armed.get());
        Ok(())
    }

    #[test]
    fn no_taskbar_window_is_not_verified() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        guard.restore()?;
        shell.available.set(false);
        assert_eq!(guard.verify()?, Verify::NotShown);
        assert!(!guard.seen_now());
        assert!(matches!(guard.finish(), Err(GuardError::NotShown)));
        assert!(recovery.armed.get());
        assert_eq!(
            fx.journal.read(),
            JournalRead::Valid(Journal::restored(false))
        );
        Ok(())
    }

    #[test]
    fn the_saved_setting_is_only_written_to_put_the_users_value_back() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        assert!(!shell.calls.borrow().contains(&"save_autohide"));
        assert_eq!(shell.saved.get(), Some(false));
        guard.restore()?;
        // Already saved as the user had it: nothing to write.
        assert!(!shell.calls.borrow().contains(&"save_autohide"));
        Ok(())
    }

    #[test]
    fn a_journal_held_at_the_end_shows_the_taskbar_and_leaves_autohide_alone() -> TestResult {
        let fx = fixture()?;
        // The owner's own taskbar is on auto-hide.
        let shell = FakeShell::new(true);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        guard.hide(HideMode::Full)?;
        assert!(recovery.armed.get());

        // Another program holds the journal past the patient read.
        fx.journal.remove()?;
        std::fs::create_dir(fx.journal.path())?;
        assert!(matches!(
            guard.restore(),
            Err(GuardError::JournalUnreadable)
        ));
        assert!(shell.primary_visible.get());
        assert!(shell.autohide.get(), "auto-hide was switched off");
        assert!(!shell.calls.borrow().contains(&"set_autohide"));
        // The journal and the safety net stay for a later try.
        assert!(fx.journal.path().exists());
        assert!(recovery.armed.get());
        assert_eq!(guard.verify()?, Verify::Unreadable);
        assert!(guard.finish().is_ok());
        assert!(fx.journal.path().exists());
        assert!(recovery.armed.get());

        // Once it is free, the watchdog's next try puts the user's own back.
        std::fs::remove_dir(fx.journal.path())?;
        fx.journal.write(&Journal::new(true))?;
        assert_eq!(guard.restore()?.autohide_restored_to, Some(true));
        assert!(shell.autohide.get());
        assert_eq!(guard.verify()?, Verify::Held { autohide: true });
        guard.finish()?;
        assert_eq!(fx.journal.read(), JournalRead::Missing);
        Ok(())
    }

    #[test]
    fn a_journal_that_cannot_be_read_refuses_the_hide() -> TestResult {
        let fx = fixture()?;
        let shell = FakeShell::new(false);
        let recovery = FakeRecovery::default();
        let guard = TaskbarGuard::new(&shell, fx.journal.clone(), &recovery);
        std::fs::create_dir(fx.journal.path())?;
        assert!(matches!(
            guard.hide(HideMode::Full),
            Err(GuardError::JournalUnreadable)
        ));
        assert!(!shell.autohide.get());
        assert!(shell.primary_visible.get());
        Ok(())
    }
}
