//! Windows side of the watchdog.

use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use serde::Serialize;
use taskbar_guard::logfile::RotatingFile;
use taskbar_guard::peek::shown_at;
use taskbar_guard::quiet::{QuietHours, QuietRead};
use taskbar_guard::windows::peek::{Peek, peek_primary, primary_bounds};
use taskbar_guard::windows::process::WatchedProcess;
use taskbar_guard::windows::quiet::{QuietHold, ShellQuietHours};
use taskbar_guard::windows::{RunOnceRecovery, WindowsShell, app_is_running, instance};
use taskbar_guard::{
    GuardError, JournalRead, JournalStore, QuietAnswer, QuietCall, QuietGuard, QuietStore,
    TaskbarGuard, TaskbarShell, Verify, paths,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CreateMutexW, DETACHED_PROCESS,
    ReleaseMutex, WaitForSingleObject,
};
use windows::core::w;

use crate::{Command, RESTORE_ATTEMPTS, RESTORE_RETRY_DELAY_MS, Settle, SettleStep};

/// Watchdog log: small, it only records restores.
const LOG_MAX_BYTES: u64 = 128 * 1024;

pub fn execute(command: Command) -> ExitCode {
    match command {
        Command::Spawn { pid, created } => spawn_watcher(pid, created),
        Command::Watch { pid, created } => watch(pid, created),
        Command::Restore => {
            let code = restore_unless_running("restore requested", Ending::Expected);
            // The installer stops every watchdog process next; a helper
            // still holding the quiet-hours object after a change finishes
            // first.
            drop(Settling::wait(QUIET_LINGER * 3));
            code
        }
        Command::Status => print_status(),
        Command::Quiet(call) => quiet_call(call),
    }
}

/// One call to Windows' Do Not Disturb for the app, answered on stdout as
/// one line of JSON. This process always finishes its call: it is never
/// stopped, whoever asked.
///
/// It holds one quiet-hours object through the call and, when the call
/// changed the setting, for `QUIET_LINGER` after answering. In CI, every
/// time a process changed the setting and let go of the object at once,
/// Windows' notification service stopped starting the object for new
/// processes: they waited about two minutes (`CO_E_SERVER_EXEC_FAILURE`) or
/// until the next change, and Windows' own Do Not Disturb button with them.
/// A process that held an object across the change never caused it, and
/// Windows' own button lives in the long-lived shell
/// (scripts/ci/quiet-stall.ps1 checks both on every run).
fn quiet_call(call: QuietCall) -> ExitCode {
    // SAFETY: this process's first COM call, before the quiet-hours object
    // is made.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let hold = QuietHold::new().ok();
    let quiet = QuietGuard::new(ShellQuietHours, QuietStore::in_dir(&paths::data_dir()));
    let answer = QuietAnswer::of(&quiet, call);
    // Taken before answering, so `--restore` can't miss it.
    let settling = answer.changed.then(|| Settling::wait(Duration::ZERO));
    let Ok(line) = serde_json::to_string(&answer) else {
        return ExitCode::FAILURE;
    };
    // The app may have stopped waiting (it quit): the call is done anyway,
    // so a closed pipe is fine.
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
    if answer.changed {
        // Another helper is still settling its own change: take turns.
        let settling = settling.flatten().or_else(|| Settling::wait(QUIET_LINGER));
        std::thread::sleep(QUIET_LINGER);
        drop(settling);
    }
    drop(hold);
    ExitCode::SUCCESS
}

/// How long a helper that changed Do Not Disturb keeps its object after
/// answering. The longest a read waited on Windows applying a change in CI
/// was 4.5 s.
const QUIET_LINGER: Duration = Duration::from_secs(5);

/// Held by a helper while it lets a change settle, so `--restore` (the
/// installer's last step before it stops every watchdog process) can wait
/// for it.
struct Settling(HANDLE);

impl Settling {
    /// Takes the session's settling lock, waiting up to `wait`.
    fn wait(wait: Duration) -> Option<Self> {
        let name = w!("Local\\KaleoDockQuietSettling");
        // SAFETY: a named mutex, not owned yet; the handle is closed below
        // or by `Drop`.
        let mutex = unsafe { CreateMutexW(None, false, name) }.ok()?;
        let ms = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: waits on the handle made above.
        let got = unsafe { WaitForSingleObject(mutex, ms) };
        if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
            Some(Self(mutex))
        } else {
            // SAFETY: closed once; not owned, so nothing to release.
            let _ = unsafe { CloseHandle(mutex) };
            None
        }
    }
}

impl Drop for Settling {
    fn drop(&mut self) {
        // SAFETY: this thread owns the mutex (`wait` took it).
        let _ = unsafe { ReleaseMutex(self.0) };
        // SAFETY: closed once, here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn log(message: &str) {
    let Ok(mut file) = RotatingFile::open(&paths::logs_dir(), "watchdog", LOG_MAX_BYTES, 1) else {
        return;
    };
    let pid = std::process::id();
    let _ = writeln!(file, "{} watchdog[{pid}] {message}", unix_seconds());
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn guard() -> TaskbarGuard<WindowsShell, RunOnceRecovery> {
    let exe = std::env::current_exe().unwrap_or_default();
    TaskbarGuard::new(
        WindowsShell,
        JournalStore::in_dir(&paths::data_dir()),
        RunOnceRecovery::new(&exe),
    )
}

fn spawn_watcher(pid: u32, created: u64) -> ExitCode {
    let Ok(exe) = std::env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let detached = DETACHED_PROCESS.0 | CREATE_NEW_PROCESS_GROUP.0;
    let start = |flags: u32| {
        std::process::Command::new(&exe)
            .args(["--watch", &pid.to_string(), &created.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(flags)
            .spawn()
    };
    // Leave the app's job object if allowed, so closing that job (some
    // launchers do) doesn't end the watchdog. Not every job allows it.
    let child = start(detached | CREATE_BREAKAWAY_FROM_JOB.0).or_else(|_| start(detached));
    match child {
        Ok(child) => {
            println!("{}", child.id());
            ExitCode::SUCCESS
        }
        Err(err) => {
            log(&format!("could not start the watcher: {err}"));
            ExitCode::FAILURE
        }
    }
}

/// How the dock ended. Quit exits with code 0; End task, a crash or a
/// panic end it with another code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    Expected,
    Unexpected,
}

/// How long an auto-hidden taskbar stays up after the dock ended
/// unexpectedly, so the user sees it is back.
const PEEK_FOR: Duration = Duration::from_secs(3);

/// How long putting Do Not Disturb back may take before the watchdog gives
/// up and leaves it to the next start.
const QUIET_WAIT: Duration = Duration::from_secs(5);

fn watch(pid: u32, created: u64) -> ExitCode {
    let Some(app) = WatchedProcess::open(pid, created) else {
        // The app is already gone. Restore anyway: that is our whole job.
        return restore_unless_running("app ended before the watch began", Ending::Unexpected);
    };
    if !app.wait_for_exit() {
        log("waiting on the app failed, restoring to be safe");
    }
    let code = app.exit_code();
    drop(app);
    let ending = if code == Some(0) {
        Ending::Expected
    } else {
        Ending::Unexpected
    };
    let reason = match code {
        Some(code) => format!("app ended (exit code {code:#x})"),
        None => "app ended (exit code unknown)".to_owned(),
    };
    restore_unless_running(&reason, ending)
}

/// Restores the taskbar unless a Kaleo Dock instance is running: a new
/// instance owns the taskbar state and restoring would undo its hide. Each
/// attempt holds the instance lock, so a copy that starts meanwhile waits
/// for the restore to finish instead of having its hide undone.
fn restore_unless_running(reason: &str, ending: Ending) -> ExitCode {
    for attempt in 1..=RESTORE_ATTEMPTS {
        let held = match instance::try_claim() {
            Ok(Some(lock)) => Some(lock),
            Ok(None) => {
                log(&format!("{reason}; an instance is running, nothing to do"));
                return ExitCode::SUCCESS;
            }
            // Can't tell: restoring is the safe side.
            Err(_) => None,
        };
        let result = guard().restore();
        drop(held);
        match result {
            Ok(report) => {
                log(&format!("{reason}; restored ({report:?})"));
                return match report.autohide_restored_to {
                    None => {
                        restore_quiet_unless_running(reason);
                        ExitCode::SUCCESS
                    }
                    Some(true) if ending == Ending::Unexpected => verify_with_peek(reason),
                    Some(_) => {
                        restore_quiet_unless_running(reason);
                        verify_restore()
                    }
                };
            }
            Err(GuardError::ShellUnavailable) if attempt < RESTORE_ATTEMPTS => {
                std::thread::sleep(Duration::from_millis(RESTORE_RETRY_DELAY_MS));
            }
            Err(err) => {
                // The sign-in safety net stays armed and retries next time.
                log(&format!("{reason}; restore failed: {err}"));
                restore_quiet_unless_running(reason);
                return ExitCode::FAILURE;
            }
        }
    }
    restore_quiet_unless_running(reason);
    ExitCode::FAILURE
}

/// Puts the user's Do Not Disturb setting back if the dock changed it,
/// unless a dock is running again (it owns the journal then). Runs after the
/// taskbar is back and its peek has started: the taskbar matters most and
/// never waits on this.
///
/// The call runs in a helper (this program, `--quiet-restore`) rather than
/// on a thread here. The watchdog waits at most `QUIET_WAIT` and then ends;
/// a thread would be cut off mid-call when it does, and a caller that goes
/// away during a change makes Windows' server keep every new caller waiting
/// for minutes (seen in CI after quit). The helper always finishes its call
/// and lets its change settle (`quiet_call`).
fn restore_quiet_unless_running(reason: &str) {
    let held = match instance::try_claim() {
        Ok(Some(lock)) => Some(lock),
        Ok(None) => return,
        // Can't tell: putting the user's setting back is the safe side.
        Err(_) => None,
    };
    let begun = std::time::Instant::now();
    let answer = std::env::current_exe()
        .map_err(|err| err.to_string())
        .and_then(|exe| QuietAnswer::ask(&exe, QuietCall::Restore, QUIET_WAIT));
    let ms = begun.elapsed().as_millis();
    drop(held);
    match answer {
        Ok(QuietAnswer {
            restored: Some(done),
            ..
        }) => log(&format!("{reason}; Do Not Disturb: {done} in {ms} ms")),
        // The journal stays: the next start or the sign-in safety net tries
        // again.
        Ok(QuietAnswer {
            restore_error: Some(err),
            ..
        }) => log(&format!(
            "{reason}; Do Not Disturb restore failed in {ms} ms: {err}"
        )),
        Ok(_) => {}
        Err(err) => log(&format!(
            "{reason}; Do Not Disturb restore still running in a helper after {ms} ms ({err}); \
             it finishes on its own, and the next start checks again"
        )),
    }
}

/// After an unexpected end the restored taskbar is back but auto-hidden,
/// and the screen's edge looks empty. Shows it for a moment while the
/// restore is verified; the auto-hide setting itself is left alone.
fn verify_with_peek(reason: &str) -> ExitCode {
    let peek = std::thread::Builder::new()
        .name("peek".to_owned())
        .spawn(|| peek_primary(PEEK_FOR));
    restore_quiet_unless_running(reason);
    let verified = verify_restore();
    match peek.map(std::thread::JoinHandle::join) {
        Ok(Ok(Peek::Shown)) => log("showed the auto-hidden taskbar for 3 s"),
        Ok(Ok(Peek::LeftToExplorer)) => {
            log("showed the auto-hidden taskbar; the user reached for it, Explorer hides it");
        }
        Ok(Ok(Peek::NotNeeded)) => log("taskbar already on screen, no need to show it"),
        Ok(Ok(Peek::NotShown)) => log("could not show the auto-hidden taskbar"),
        Ok(Ok(Peek::Refused {
            hidden,
            shown_at,
            now,
        })) => log(&format!(
            "could not show the auto-hidden taskbar: Explorer kept it at {now:?}, \
             hidden at {hidden:?}, asked for {shown_at:?}"
        )),
        Ok(Err(_)) | Err(_) => log("showing the auto-hidden taskbar failed"),
    }
    verified
}

/// Watches the restored auto-hide setting for a few seconds and sets it
/// again if Windows changes it back. Removes the journal only once it held.
/// Each check holds the instance lock: a dock that starts meanwhile waits a
/// moment, then takes over the journal (and with it the user's setting).
fn verify_restore() -> ExitCode {
    let mut settle = Settle::default();
    let mut delay = settle.delay();
    loop {
        std::thread::sleep(delay);
        let held_lock = match instance::try_claim() {
            Ok(Some(lock)) => Some(lock),
            Ok(None) => {
                log("a dock started before the restore was verified; it keeps the journal");
                return ExitCode::SUCCESS;
            }
            Err(_) => None,
        };
        let guard = guard();
        let held = match guard.verify() {
            Ok(Verify::Held { .. }) => true,
            Ok(Verify::Reapplied { want, live, saved }) => {
                log(&format!(
                    "WARNING: auto-hide did not hold: the user's setting is {want}, \
                     Explorer had {live}, saved {saved:?}; set it again"
                ));
                false
            }
            // Already verified, or a dock hid the taskbar again.
            Ok(Verify::Clean | Verify::Hidden) => return ExitCode::SUCCESS,
            Err(err) => {
                log(&format!("WARNING: could not check auto-hide: {err}"));
                false
            }
        };
        match settle.record(held) {
            SettleStep::Wait(next) => delay = next,
            SettleStep::Verified => {
                let finished = guard.finish();
                drop(held_lock);
                return match finished {
                    Ok(()) => {
                        log("auto-hide held; restore verified");
                        ExitCode::SUCCESS
                    }
                    Err(err) => {
                        log(&format!("ERROR: could not remove the journal: {err}"));
                        ExitCode::FAILURE
                    }
                };
            }
            SettleStep::GiveUp => {
                log(
                    "ERROR: Windows kept changing auto-hide back; the journal stays so the \
                     next start and the sign-in safety net put the user's setting back again",
                );
                return ExitCode::FAILURE;
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    shell_running: bool,
    primary_taskbar_visible: Option<bool>,
    autohide: Option<bool>,
    /// Left, top, right, bottom of the primary taskbar window.
    taskbar_rect: Option<[i32; 4]>,
    /// Whether the primary taskbar is inside its monitor (shown), not slid
    /// off its edge by auto-hide.
    taskbar_on_screen: Option<bool>,
    journal: &'static str,
    app_running: bool,
    /// Windows' quiet-hours profile (Do Not Disturb), if it can be read.
    quiet_profile: Option<String>,
    /// The Do Not Disturb journal: "missing", "present" or "corrupt".
    quiet_journal: &'static str,
}

fn print_status() -> ExitCode {
    let journal = match JournalStore::in_dir(&paths::data_dir()).read() {
        JournalRead::Missing => "missing",
        JournalRead::Valid(journal) if journal.restored => "restored",
        JournalRead::Valid(_) => "present",
        JournalRead::Corrupt => "corrupt",
    };
    let quiet_journal = match QuietStore::in_dir(&paths::data_dir()).read() {
        QuietRead::Missing => "missing",
        QuietRead::Valid(_) => "present",
        QuietRead::Corrupt => "corrupt",
    };
    // SAFETY: COM for this thread, before the quiet-hours object is made.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let bounds = primary_bounds();
    let status = Status {
        shell_running: taskbar_guard::windows::primary_taskbar().is_some(),
        primary_taskbar_visible: taskbar_guard::windows::primary_taskbar_visible(),
        autohide: WindowsShell.is_autohide().ok(),
        taskbar_rect: bounds.map(|(rect, _)| [rect.left, rect.top, rect.right, rect.bottom]),
        taskbar_on_screen: bounds.map(|(rect, monitor)| shown_at(rect, monitor).is_none()),
        journal,
        app_running: app_is_running(),
        quiet_profile: ShellQuietHours.profile().ok(),
        quiet_journal,
    };
    match serde_json::to_string(&status) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}
