//! Taskbar service: decides when the Windows taskbar is hidden and makes sure
//! it comes back. The hide and restore mechanics live in `taskbar-guard`,
//! shared with the watchdog.

use std::time::{Duration, Instant};

use taskbar_guard::{
    GuardError, HideMode, HideReport, LogonRecovery, RestoreReport, Shown, TaskbarGuard,
    TaskbarShell,
};
use tracing::{info, warn};

/// Why the taskbar is or isn't hidden right now. Shown in diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskbarState {
    Visible,
    Hidden {
        mode: HideMode,
    },
    /// No watchdog: we keep the taskbar rather than risk losing it.
    KeptNoWatchdog,
    /// Hiding failed and was rolled back.
    KeptAfterError,
    /// Explorer wasn't running yet (an early start at sign-in, or a restart
    /// in progress). The taskbar is hidden once it appears.
    WaitingForShell,
}

pub struct TaskbarService<S, R> {
    guard: TaskbarGuard<S, R>,
    mode: HideMode,
    state: TaskbarState,
    /// Set by [`Self::end`]: the app is ending, and nothing hides the
    /// taskbar again.
    ended: bool,
}

impl<S: TaskbarShell, R: LogonRecovery> TaskbarService<S, R> {
    pub fn new(guard: TaskbarGuard<S, R>, mode: HideMode) -> Self {
        Self {
            guard,
            mode,
            state: TaskbarState::Visible,
            ended: false,
        }
    }

    #[must_use]
    pub fn state(&self) -> TaskbarState {
        self.state
    }

    #[must_use]
    pub fn guard(&self) -> &TaskbarGuard<S, R> {
        &self.guard
    }

    /// Hides the taskbar, but only once a watchdog is guarding us.
    pub fn hide(&mut self, watchdog_running: bool) -> TaskbarState {
        if self.ended {
            return self.state;
        }
        if !watchdog_running {
            warn!("watchdog is not running, keeping the Windows taskbar");
            self.state = TaskbarState::KeptNoWatchdog;
            return self.state;
        }
        self.state = match self.guard.hide(self.mode) {
            Ok(HideReport {
                original_autohide,
                original_from_journal,
                saved_autohide,
                logon_recovery_armed,
                steps,
            }) => {
                info!(
                    ?self.mode,
                    original_autohide,
                    original_from_journal,
                    ?saved_autohide,
                    logon_recovery_armed,
                    ready_ms = steps.ready_ms,
                    hide_asked_ms = steps.hide_asked_ms,
                    autohide_ms = steps.autohide_ms,
                    "taskbar hidden"
                );
                TaskbarState::Hidden { mode: self.mode }
            }
            Err(GuardError::ShellUnavailable) => {
                // Nothing reached a shell. A journal written on the way stays:
                // the watchdog restores from it if we end before Explorer
                // starts, and the next hide reuses it.
                info!("Explorer isn't running yet; the taskbar is hidden once it starts");
                TaskbarState::WaitingForShell
            }
            Err(err) => {
                warn!(%err, "could not hide the taskbar, rolling back");
                // restore() logs its own failure; the watchdog retries.
                let _ = self.restore();
                TaskbarState::KeptAfterError
            }
        };
        self.state
    }

    /// Explorer (re)started: hide the new taskbar, or do the hide that had
    /// to wait for it.
    pub fn shell_started(&mut self) -> TaskbarState {
        if self.state == TaskbarState::WaitingForShell {
            return self.hide(true);
        }
        self.reassert();
        self.state
    }

    /// Hides it again after Windows brought it back (Explorer restart, resume,
    /// Start menu). No-op unless we are in a hidden state.
    pub fn reassert(&mut self) {
        if self.ended {
            return;
        }
        if let TaskbarState::Hidden { mode } = self.state
            && let Err(err) = self.guard.reassert(mode)
        {
            warn!(%err, "could not hide the taskbar again");
        }
    }

    /// The app is ending: restores the taskbar, and no hide runs after this
    /// one. A change that held the service while the end waited ran before
    /// it, so this restore is the last word.
    pub fn end(&mut self) -> Result<RestoreReport, GuardError> {
        self.ended = true;
        self.restore()
    }

    /// Restores the taskbar. Safe to call any number of times.
    pub fn restore(&mut self) -> Result<RestoreReport, GuardError> {
        let result = self.guard.restore();
        match &result {
            // Said only once the taskbar is seen on screen: a show is only
            // posted to Explorer, and the app can end before Explorer acts.
            Ok(
                report @ RestoreReport {
                    shown: Shown::Visible { .. } | Shown::NoTaskbar,
                    ..
                },
            ) => info!(?report, "taskbar restored; the watchdog verifies it held"),
            Ok(report) => warn!(
                ?report,
                "taskbar asked back, but not on screen yet; the watchdog checks again"
            ),
            Err(err) => warn!(%err, "taskbar restore failed; the watchdog will retry"),
        }
        if result.is_ok() {
            self.state = TaskbarState::Visible;
        }
        result
    }
}

/// What to do when Windows shows the hidden taskbar again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reshown {
    /// Hide it again.
    Hide,
    /// It came back too often: something is fighting us (another taskbar
    /// tool, a shell bug). Leave it for [`ShowRate::PAUSE`], then hide it
    /// again, rather than spin or give up for good.
    Pause,
}

/// How often the taskbar has come back lately.
#[derive(Debug, Clone, Copy)]
pub struct ShowRate {
    window_start: Instant,
    count: u32,
    /// Until then the dock's own change (edge, size, display scale) is
    /// settling: Windows shows its taskbar again many times as it lays
    /// the screen out anew, and that is not a fight.
    settling_until: Option<Instant>,
}

impl ShowRate {
    /// More shows than this within [`Self::WINDOW`] is a fight.
    pub const MAX: u32 = 10;
    pub const WINDOW: Duration = Duration::from_secs(5);
    pub const PAUSE: Duration = Duration::from_secs(30);
    /// How long after the dock's own change shows are hidden without
    /// being counted.
    pub const SETTLE: Duration = Duration::from_secs(5);

    pub const fn new(now: Instant) -> Self {
        Self {
            window_start: now,
            count: 0,
            settling_until: None,
        }
    }

    /// The dock changed the screen's layout itself at `now`: the shows of
    /// the next [`Self::SETTLE`] are Windows catching up, and count for
    /// nothing. The count starts again after it.
    pub fn settle(&mut self, now: Instant) {
        *self = Self::new(now);
        self.settling_until = Some(now + Self::SETTLE);
    }

    /// The taskbar was shown at `now`.
    pub fn shown(&mut self, now: Instant) -> Reshown {
        if let Some(until) = self.settling_until {
            if now < until {
                return Reshown::Hide;
            }
            *self = Self::new(now);
        }
        if now.duration_since(self.window_start) > Self::WINDOW {
            *self = Self::new(now);
        }
        self.count += 1;
        if self.count > Self::MAX {
            *self = Self::new(now);
            Reshown::Pause
        } else {
            Reshown::Hide
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io;

    use taskbar_guard::JournalStore;

    use super::*;

    struct Shell {
        autohide: Cell<bool>,
        visible: Cell<bool>,
        fails: Fails,
        running: Cell<bool>,
    }

    /// Which step of a hide Windows refuses.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Fails {
        Nothing,
        /// The hide asked once auto-hide is on: halfway.
        HideAfterAutoHide,
        /// Auto-hide itself, after the taskbar was asked to go (KD-532).
        AutoHide,
    }

    impl TaskbarShell for &Shell {
        fn is_autohide(&self) -> Result<bool, GuardError> {
            if !self.running.get() {
                return Err(GuardError::ShellUnavailable);
            }
            Ok(self.autohide.get())
        }
        fn set_autohide(&self, on: bool) -> Result<(), GuardError> {
            if on && self.fails == Fails::AutoHide {
                return Err(GuardError::ShellCall {
                    call: "ABM_SETSTATE",
                });
            }
            self.autohide.set(on);
            Ok(())
        }
        fn saved_autohide(&self) -> Option<bool> {
            None
        }
        fn save_autohide(&self, _on: bool) -> Result<(), GuardError> {
            Ok(())
        }
        fn hide_primary(&self) -> Result<(), GuardError> {
            if self.fails == Fails::HideAfterAutoHide && self.autohide.get() {
                return Err(GuardError::ShellCall { call: "hide" });
            }
            self.visible.set(false);
            Ok(())
        }
        fn show_all(&self) -> Result<(), GuardError> {
            if !self.running.get() {
                return Err(GuardError::ShellUnavailable);
            }
            self.visible.set(true);
            Ok(())
        }
        fn primary_visible(&self) -> Option<bool> {
            self.running.get().then(|| self.visible.get())
        }
    }

    struct NoRecovery;
    impl LogonRecovery for NoRecovery {
        fn arm(&self) -> io::Result<()> {
            Ok(())
        }
        fn disarm(&self) -> io::Result<()> {
            Ok(())
        }
    }

    fn shell(fails: Fails) -> Shell {
        Shell {
            autohide: Cell::new(false),
            visible: Cell::new(true),
            fails,
            running: Cell::new(true),
        }
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn never_hides_without_a_watchdog() -> TestResult {
        let dir = tempfile::tempdir()?;
        let shell = shell(Fails::Nothing);
        let guard = TaskbarGuard::new(&shell, JournalStore::in_dir(dir.path()), NoRecovery);
        let mut service = TaskbarService::new(guard, HideMode::Full);
        assert_eq!(service.hide(false), TaskbarState::KeptNoWatchdog);
        assert!(shell.visible.get());
        assert!(!shell.autohide.get());
        Ok(())
    }

    #[test]
    fn rolls_back_when_hiding_fails_halfway() -> TestResult {
        let dir = tempfile::tempdir()?;
        let shell = shell(Fails::HideAfterAutoHide);
        let guard = TaskbarGuard::new(&shell, JournalStore::in_dir(dir.path()), NoRecovery);
        let mut service = TaskbarService::new(guard, HideMode::Full);
        assert_eq!(service.hide(true), TaskbarState::KeptAfterError);
        // Auto-hide had already been switched on; it must be switched back.
        assert!(!shell.autohide.get());
        assert!(shell.visible.get());
        Ok(())
    }

    /// Windows refuses auto-hide once the taskbar was already asked to go
    /// (KD-532: before, it never went). It is shown again, auto-hide stays
    /// as it was and the journal says restored.
    #[test]
    fn shows_the_taskbar_again_when_auto_hide_is_refused_after_it_went() -> TestResult {
        let dir = tempfile::tempdir()?;
        let journal = JournalStore::in_dir(dir.path());
        let shell = shell(Fails::AutoHide);
        let guard = TaskbarGuard::new(&shell, journal.clone(), NoRecovery);
        let mut service = TaskbarService::new(guard, HideMode::Full);
        assert_eq!(service.hide(true), TaskbarState::KeptAfterError);
        assert_eq!(service.state(), TaskbarState::KeptAfterError);
        assert!(shell.visible.get());
        assert!(!shell.autohide.get());
        assert!(matches!(
            journal.read(),
            taskbar_guard::JournalRead::Valid(written) if written.restored && !written.original_autohide
        ));
        Ok(())
    }

    #[test]
    fn hides_reasserts_and_restores() -> TestResult {
        let dir = tempfile::tempdir()?;
        let shell = shell(Fails::Nothing);
        let guard = TaskbarGuard::new(&shell, JournalStore::in_dir(dir.path()), NoRecovery);
        let mut service = TaskbarService::new(guard, HideMode::Full);
        assert_eq!(
            service.hide(true),
            TaskbarState::Hidden {
                mode: HideMode::Full
            }
        );
        shell.visible.set(true);
        service.reassert();
        assert!(!shell.visible.get());
        service.restore()?;
        assert_eq!(service.state(), TaskbarState::Visible);
        service.reassert();
        assert!(shell.visible.get());
        Ok(())
    }

    #[test]
    fn nothing_hides_the_taskbar_after_the_end() -> TestResult {
        let dir = tempfile::tempdir()?;
        let shell = shell(Fails::Nothing);
        let guard = TaskbarGuard::new(&shell, JournalStore::in_dir(dir.path()), NoRecovery);
        let mut service = TaskbarService::new(guard, HideMode::Full);
        service.hide(true);
        service.end()?;
        assert!(shell.visible.get());
        // A hide, a reassert or an Explorer restart that comes in late.
        assert_eq!(service.hide(true), TaskbarState::Visible);
        service.reassert();
        assert_eq!(service.shell_started(), TaskbarState::Visible);
        assert!(shell.visible.get());
        assert!(!shell.autohide.get());
        Ok(())
    }

    #[test]
    fn hides_once_explorer_starts() -> TestResult {
        let dir = tempfile::tempdir()?;
        let shell = shell(Fails::Nothing);
        shell.running.set(false);
        let guard = TaskbarGuard::new(&shell, JournalStore::in_dir(dir.path()), NoRecovery);
        let mut service = TaskbarService::new(guard, HideMode::Full);
        assert_eq!(service.hide(true), TaskbarState::WaitingForShell);
        shell.running.set(true);
        assert_eq!(
            service.shell_started(),
            TaskbarState::Hidden {
                mode: HideMode::Full
            }
        );
        assert!(!shell.visible.get());
        assert!(shell.autohide.get());
        service.restore()?;
        assert!(shell.visible.get());
        assert!(!shell.autohide.get());
        Ok(())
    }

    #[test]
    fn the_taskbar_is_hidden_again_until_it_comes_back_too_often() {
        let start = Instant::now();
        let mut rate = ShowRate::new(start);
        for _ in 0..ShowRate::MAX {
            assert_eq!(rate.shown(start), Reshown::Hide);
        }
        assert_eq!(rate.shown(start), Reshown::Pause);
        // After the pause the count starts again.
        let later = start + ShowRate::PAUSE;
        assert_eq!(rate.shown(later), Reshown::Hide);
    }

    #[test]
    fn shows_while_the_docks_own_change_settles_never_pause() {
        let start = Instant::now();
        let mut rate = ShowRate::new(start);
        rate.settle(start);
        for i in 0..100u32 {
            let at = start + Duration::from_millis(u64::from(i) * 40);
            assert_eq!(rate.shown(at), Reshown::Hide);
        }
        // Once it has settled, a fight is a fight again.
        let after = start + ShowRate::SETTLE;
        for _ in 0..ShowRate::MAX {
            assert_eq!(rate.shown(after), Reshown::Hide);
        }
        assert_eq!(rate.shown(after), Reshown::Pause);
    }

    #[test]
    fn shows_spread_over_time_never_pause() {
        let start = Instant::now();
        let mut rate = ShowRate::new(start);
        for i in 0..100u32 {
            let at = start + Duration::from_secs(u64::from(i)) * 6;
            assert_eq!(rate.shown(at), Reshown::Hide);
        }
    }
}
