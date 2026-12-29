//! Windows side of the watchdog.

use std::cell::Cell;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use serde::Serialize;
use taskbar_guard::logfile::RotatingFile;
use taskbar_guard::peek::shown_at;
use taskbar_guard::quiet::{QuietError, QuietHours, QuietRead, ask_or_saved};
use taskbar_guard::wallpaper;
use taskbar_guard::windows::instance::Claim;
use taskbar_guard::windows::peek::{Peek, peek_primary, primary_bounds};
use taskbar_guard::windows::process::{self, Settled, Waited, WatchedProcess};
use taskbar_guard::windows::quiet::{ShellQuietHours, saved};
use taskbar_guard::windows::{RunOnceRecovery, WindowsShell, app_is_running, instance};
use taskbar_guard::{
    COULD_NOT_START, JournalRead, JournalStore, QuietAnswer, QuietCall, QuietGuard, QuietStore,
    START_LIMIT, START_LIMIT_TASKBAR_HIDDEN, Shown, TaskbarGuard, TaskbarShell, Verify, paths,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS,
};

use crate::{Command, Settle, SettleStep, ShowRetry};

/// Watchdog log: small, it only records restores.
const LOG_MAX_BYTES: u64 = 128 * 1024;

pub fn execute(command: Command) -> ExitCode {
    match command {
        Command::Spawn { pid, created } => spawn_watcher(pid, created),
        Command::Watch { pid, created } => watch(pid, created),
        Command::Restore => {
            // The uninstaller asks right after killing the dock, which may
            // not have fully ended yet.
            restore_unless_running(
                "restore requested",
                Ending::Expected,
                ENDING_APP_WAIT,
                REST_WAIT_REQUESTED,
            )
        }
        Command::Status => print_status(),
        Command::Quiet(call) => quiet_call(call),
        Command::Wallpaper => crate::wallpaper::put_back(),
        Command::Stack { pid, tid } => crate::stack::print(pid, tid),
        Command::ForgetAccounts => crate::accounts::forget(),
    }
}

/// One call to Windows' Do Not Disturb for the app, answered on stdout as
/// one line of JSON. Windows' object is undocumented and can take minutes
/// to answer; in this process a call that never returns costs nothing but
/// the process (the app's quiet.rs).
///
/// Calls that may change the setting take turns for the whole call. A
/// switch the app asked for and a put-back started when it quit can both be
/// waiting on Windows; when Windows answers again they run one after the
/// other, and a switch whose turn comes after the app has gone is dropped,
/// and the exit rule applied instead. So a late switch never overrides
/// the put-back.
fn quiet_call(call: QuietCall) -> ExitCode {
    // SAFETY: this process's first COM call, before the quiet-hours object
    // is made.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let begun = std::time::Instant::now();
    // Held until this process ends. If it can't be had, the call goes ahead
    // all the same: an unanswered switch must not block a put-back forever.
    // A read only checks: it never waits, and journals a switch made in
    // Windows only while no other call may be changing the setting.
    let patience = if call == QuietCall::Read {
        Duration::ZERO
    } else {
        QUIET_TURN_WAIT
    };
    let turn = instance::claim_quiet_turn(patience);
    let has_turn = matches!(turn, Ok(Claim::Owned(_)));
    let turn_ms = begun.elapsed().as_millis();
    let store = QuietStore::in_dir(&paths::data_dir());
    // The ended dock's put-back, now its turn has come: a dock that started
    // meanwhile owns the setting, and its own start-up check (queued behind
    // this turn) puts back what the ended one left.
    if call == QuietCall::RestoreAfterEnd && app_is_running() {
        log("Do Not Disturb helper: a dock started meanwhile; its start-up check puts it back");
        let Ok(line) = serde_json::to_string(&QuietAnswer::default()) else {
            return ExitCode::FAILURE;
        };
        let _ = writeln!(std::io::stdout(), "{line}");
        return ExitCode::SUCCESS;
    }
    // A put-back that owes nothing (no journal, or the last change was the
    // user's) never reaches Windows.
    if !call.is_restore() || store.read().may_owe() {
        if ci_word("KALEO_CI_QUIET_STALL", "away") {
            return away();
        }
        ci_stall("KALEO_CI_QUIET_STALL");
        if matches!(call, QuietCall::Set(..)) {
            // A slow Windows makes this first call wait. Whether the switch
            // still stands is decided once it has answered, not before.
            let _ = shell_quiet(call).profile();
        }
    }
    let dropped = matches!(call, QuietCall::Set(..)) && !app_is_running();
    let shell = shell_quiet(call);
    let garbled = Garbled(shell);
    let mangled = Mangled {
        shell,
        puts: Cell::new(0),
    };
    let hours: &dyn QuietHours = if ci_word("KALEO_CI_QUIET_STALL", "garbled") {
        &garbled
    } else if ci_word("KALEO_CI_QUIET_STALL", "mangled") {
        &mangled
    } else {
        &shell
    };
    let quiet = QuietGuard::new(hours, store);
    let answer = if dropped {
        let mut answer = QuietAnswer::of(&quiet, QuietCall::Restore);
        answer.set_error = Some("Kaleo Dock has ended; the switch was dropped".to_owned());
        answer
    } else if call == QuietCall::Read && !has_turn {
        QuietAnswer::read(&quiet)
    } else {
        QuietAnswer::of(&quiet, call)
    };
    // A slow call says where the time went, even once the dock has gone.
    let windows_ms = begun.elapsed().as_millis().saturating_sub(turn_ms);
    if turn_ms + windows_ms >= SLOW_CALL_MS {
        log(&format!(
            "Do Not Disturb helper {call:?}: {turn_ms} ms waiting for its turn, then {windows_ms} ms for Windows"
        ));
    }
    let Ok(line) = serde_json::to_string(&answer) else {
        return ExitCode::FAILURE;
    };
    // The app may have stopped waiting (it quit): the call is done anyway,
    // so a closed pipe is fine.
    let _ = writeln!(std::io::stdout(), "{line}");
    ExitCode::SUCCESS
}

/// What a helper says when Windows' quiet-hours object can't be reached.
fn away() -> ExitCode {
    let answer = QuietAnswer {
        read_error: Some("Windows is out of reach (CI)".to_owned()),
        ..QuietAnswer::default()
    };
    let Ok(line) = serde_json::to_string(&answer) else {
        return ExitCode::FAILURE;
    };
    let _ = writeln!(std::io::stdout(), "{line}");
    ExitCode::SUCCESS
}

/// A helper call that takes this long (ms) is logged in watchdog.log.
const SLOW_CALL_MS: u128 = 1000;

/// How long a call that may change the setting waits for its turn.
const QUIET_TURN_WAIT: Duration = Duration::from_mins(10);

/// Windows' setting. Garbage it says goes to the log as it was, also when
/// the name it saved stands in for it.
fn shell_quiet(call: QuietCall) -> ShellQuietHours {
    ShellQuietHours {
        log: log_quiet,
        wait: call.garbled_wait(),
    }
}

fn log_quiet(line: &str) {
    log(&format!("Do Not Disturb: {line}"));
}

/// CI's "Windows stalls" cases (scripts/ci/quiet.ps1, wallpaper.ps1): while
/// the file named by `variable` holds a time (Unix ms) still to come, every
/// call waits for it before it reaches Windows, as calls do while Windows'
/// own service doesn't answer. Unset everywhere else.
pub(crate) fn ci_stall(variable: &str) {
    let Some(path) = std::env::var_os(variable) else {
        return;
    };
    let until = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse::<u128>().ok());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis());
    if let Some(left) = until.and_then(|until| until.checked_sub(now)) {
        std::thread::sleep(Duration::from_millis(
            u64::try_from(left).unwrap_or(u64::MAX),
        ));
    }
}

/// The same file's other words (scripts/ci/quiet.ps1): while it holds
/// "away", Windows can't be reached at all, as after a slow sign-in; while
/// it holds "garbled", it says garbage for the profile ([`Garbled`]), and
/// while it holds "mangled", it saved garbage too ([`Mangled`]).
fn ci_word(variable: &str, word: &str) -> bool {
    std::env::var_os(variable)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|text| text.trim() == word)
}

/// Windows as CI run 51529172648 found it: it takes a switch, but says a
/// few stray characters for the profile, so only what it saved is left.
struct Garbled(ShellQuietHours);

impl QuietHours for Garbled {
    fn profile(&self) -> Result<String, QuietError> {
        ask_or_saved(
            || Ok("stray".encode_utf16().collect()),
            saved,
            || {
                std::thread::sleep(self.0.wait);
            },
            log_quiet,
        )
    }

    fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
        self.0.set_profile(profile)
    }

    fn note(&self, line: &str) {
        self.0.note(line);
    }
}

/// Windows as CI job 160232837013 found it (KD-380): it has only garbage,
/// saved too, it makes garbage of the first name it is sent, and takes the
/// second as it is.
struct Mangled {
    shell: ShellQuietHours,
    puts: Cell<u32>,
}

impl QuietHours for Mangled {
    fn profile(&self) -> Result<String, QuietError> {
        if self.puts.get() > 1 {
            return self.shell.profile();
        }
        ask_or_saved(
            || Ok("stray".encode_utf16().collect()),
            || Err("staged garbage".to_owned()),
            || std::thread::sleep(self.shell.wait),
            log_quiet,
        )
    }

    fn set_profile(&self, profile: &str) -> Result<(), QuietError> {
        self.puts.set(self.puts.get() + 1);
        if self.puts.get() > 1 {
            return self.shell.set_profile(profile);
        }
        Ok(())
    }

    fn note(&self, line: &str) {
        self.shell.note(line);
    }
}

pub(crate) fn log(message: &str) {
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

/// How long putting Do Not Disturb and the wallpaper back, side by side, may
/// take after the app ended, before the watchdog ends and leaves the helpers
/// to finish on their own.
const REST_WAIT: Duration = Duration::from_secs(5);

/// The same for `--restore`. The uninstaller stops every watchdog process
/// once it returns, a helper waiting on Windows included, so it waits
/// longer than Windows' own two-minute limit for an unanswered call: the
/// user's setting and wallpaper are back before Kaleo's files go. Without a
/// journal the helper answers at once.
const REST_WAIT_REQUESTED: Duration = Duration::from_secs(150);

/// How long `--restore` waits for a dock that is ending to let go of its
/// lock. The uninstaller kills the dock just before it asks, and a killed
/// process keeps the lock until it has fully ended; without the wait the
/// restore would find it "running", do nothing, and the uninstaller would
/// then stop the helper still putting Do Not Disturb back.
const ENDING_APP_WAIT: Duration = Duration::from_secs(10);

fn watch(pid: u32, created: u64) -> ExitCode {
    let Some(app) = WatchedProcess::open(pid, created) else {
        // The app is already gone. Restore anyway: that is our whole job.
        return restore_unless_running(
            "app ended before the watch began",
            Ending::Unexpected,
            Duration::ZERO,
            REST_WAIT,
        );
    };
    if let Some(settled) = Settled::open(pid, created) {
        let limit = start_limit(JournalStore::in_dir(&paths::data_dir()).read());
        if app.wait_until_settled(&settled, limit) == Waited::TimedOut {
            return end_hung_start(&app, pid, created, limit);
        }
    }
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
    if ending == Ending::Unexpected && crate::keys::release_windows_keys() {
        log("a Windows key was still down after the app ended; let go");
    }
    restore_unless_running(&reason, ending, Duration::ZERO, REST_WAIT)
}

/// The exit code a hung start is ended with ("KD-065" in hex, more or
/// less): the log and Windows' own records then say who ended it.
const HUNG_START_CODE: u32 = 0x0000_4065;

/// How long this start may take ([`START_LIMIT`]), counted from now: the
/// app starts its watchdog once it holds the instance lock, so any earlier
/// copy has ended. Shorter when a journal says the taskbar is hidden, or
/// can't say: then the user has no taskbar while this start runs.
fn start_limit(journal: JournalRead) -> Duration {
    match journal {
        JournalRead::Missing => START_LIMIT,
        JournalRead::Valid(journal) if journal.restored => START_LIMIT,
        JournalRead::Valid(_) | JournalRead::Corrupt | JournalRead::Unreadable => {
            START_LIMIT_TASKBAR_HIDDEN
        }
    }
}

/// The app has run for its start limit ([`start_limit`]) with no dock drawn and no license
/// window (KD-065): WebView2 never answered, and the UI thread waits on it
/// for good. Ends the app, restores the taskbar a copy before it may have
/// left hidden, and says so once it is back. The message waits for OK in
/// this process, never the app's: the app's UI thread is the one stuck.
fn end_hung_start(app: &WatchedProcess, pid: u32, created: u64, limit: Duration) -> ExitCode {
    let reason = format!(
        "the dock hadn't drawn {} s after its start",
        limit.as_secs()
    );
    if process::end(pid, created, HUNG_START_CODE) {
        log(&format!("{reason}; ended it"));
    } else {
        log(&format!("ERROR: {reason}; it couldn't be ended"));
    }
    if !app.wait_for_exit_within(ENDING_APP_WAIT) {
        log(&format!(
            "{reason}; it hadn't ended {} s later",
            ENDING_APP_WAIT.as_secs()
        ));
    }
    let outcome = restore_outcome(&reason, Ending::Unexpected, ENDING_APP_WAIT, REST_WAIT);
    if outcome == Outcome::Done {
        say_could_not_start();
    }
    exit_code(outcome)
}

/// One plain Windows message, with OK: the user started Kaleo Dock and
/// would otherwise see nothing happen.
fn say_could_not_start() {
    use windows::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };
    use windows::core::{HSTRING, w};
    log("told the user Kaleo Dock couldn't start");
    // SAFETY: plain strings that outlive the call; no owner window.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(COULD_NOT_START),
            w!("Kaleo Dock"),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

/// How long a restore waits for one already under way (another watchdog,
/// the uninstaller's `--restore`, the sign-in safety net) before it gives
/// up and reports the taskbar not seen. Longer than one restore can take:
/// a minute of asking to see it, its verification and Do Not Disturb's.
const RESTORE_TURN_WAIT: Duration = Duration::from_mins(3);

/// How long the instance lock may be held by something checking it (a
/// `--status`, a Do Not Disturb helper asking whether a dock runs) before
/// the holder counts as a running dock. Those let go within milliseconds.
const BRIEF_HOLDER: Duration = Duration::from_secs(2);

/// What came of a restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Shown, and auto-hide verified (or nothing to verify).
    Done,
    /// A dock runs: the taskbar is its to manage.
    DockRunning,
    /// Not seen, or not verified: the journal and the safety net stay.
    Failed,
}

/// Restores the taskbar unless a Kaleo Dock instance is running: a new
/// instance owns the taskbar state and restoring would undo its hide.
///
/// The whole restore holds the restores' turn, so restores run one after
/// another: a busy instance lock then means a dock, never another restore
/// (KD-032: the uninstaller once read a watchdog still restoring as a
/// running dock, took that for success and removed the safety net). One
/// that finds a restore under way waits for it, then restores and verifies
/// itself, and that is its result. A restore that isn't verified arms the
/// sign-in safety net again before it ends (KD-033).
fn restore_unless_running(
    reason: &str,
    ending: Ending,
    app_wait: Duration,
    rest_wait: Duration,
) -> ExitCode {
    exit_code(restore_outcome(reason, ending, app_wait, rest_wait))
}

/// [`restore_unless_running`], saying how it went.
fn restore_outcome(
    reason: &str,
    ending: Ending,
    app_wait: Duration,
    rest_wait: Duration,
) -> Outcome {
    let turn = match instance::claim_restore_turn(Duration::ZERO) {
        Ok(Claim::Owned(turn)) => Some(turn),
        Ok(_) => {
            log(&format!(
                "{reason}; another restore is under way; waiting for it, then checking"
            ));
            match instance::claim_restore_turn(RESTORE_TURN_WAIT) {
                Ok(Claim::Owned(turn)) => Some(turn),
                Ok(_) => {
                    log(&format!(
                        "ERROR: {reason}; the restore under way didn't end in {} s; \
                         the taskbar counts as not seen",
                        RESTORE_TURN_WAIT.as_secs()
                    ));
                    keep_net(reason);
                    return Outcome::Failed;
                }
                Err(_) => None,
            }
        }
        // Can't tell: restoring is the safe side.
        Err(_) => None,
    };
    let outcome = restore_in_turn(reason, ending, app_wait, rest_wait);
    if outcome == Outcome::Failed {
        keep_net(reason);
    }
    drop(turn);
    outcome
}

fn exit_code(outcome: Outcome) -> ExitCode {
    match outcome {
        Outcome::Done | Outcome::DockRunning => ExitCode::SUCCESS,
        Outcome::Failed => ExitCode::FAILURE,
    }
}

/// Arms the sign-in safety net again, after a restore that wasn't verified.
fn keep_net(reason: &str) {
    if let Err(err) = guard().keep_net() {
        log(&format!(
            "ERROR: {reason}; the sign-in safety net could not be armed again: {err}"
        ));
    }
}

/// The restore itself, holding the restores' turn. A restore that fails
/// (Explorer restarting, an auto-hide call refused) is tried again with a
/// growing gap for at least [`ShowRetry::AT_LEAST`]. Each try holds the
/// instance lock, so a copy that starts meanwhile waits for it instead of
/// having its hide undone.
fn restore_in_turn(
    reason: &str,
    ending: Ending,
    app_wait: Duration,
    rest_wait: Duration,
) -> Outcome {
    let mut retry = ShowRetry::default();
    let mut patience = app_wait.max(BRIEF_HOLDER);
    let report = loop {
        let held = match instance::claim_within(patience) {
            Ok(Some(lock)) => Some(lock),
            Ok(None) => {
                log(&format!("{reason}; an instance is running, nothing to do"));
                return Outcome::DockRunning;
            }
            // Can't tell: restoring is the safe side.
            Err(_) => None,
        };
        patience = BRIEF_HOLDER;
        let result = guard().restore();
        drop(held);
        match result {
            Ok(report) => break report,
            Err(err) => {
                let Some(gap) = retry.next_gap() else {
                    log(&format!(
                        "ERROR: {reason}; restore failed for {} s: {err}; the journal and \
                         the sign-in safety net stay",
                        retry.waited().as_secs()
                    ));
                    restore_the_rest_unless_running(reason, rest_wait);
                    return Outcome::Failed;
                };
                if retry.waited() == gap {
                    log(&format!("{reason}; restore failed: {err}; trying again"));
                }
                std::thread::sleep(gap);
            }
        }
    };
    log(&format!("{reason}; restored ({report:?})"));
    if !matches!(report.shown, Shown::Visible { .. }) {
        match wait_until_seen(reason) {
            Outcome::Done => {}
            other => {
                restore_the_rest_unless_running(reason, rest_wait);
                return other;
            }
        }
    }
    match report.autohide_restored_to {
        None => {
            restore_the_rest_unless_running(reason, rest_wait);
            Outcome::Done
        }
        Some(true) if ending == Ending::Unexpected => verify_with_peek(reason, rest_wait),
        Some(_) => {
            restore_the_rest_unless_running(reason, rest_wait);
            verify_restore()
        }
    }
}

/// After a restore that did not see the primary taskbar on screen (Explorer
/// busy, restarting, or not acting on the show yet): looks again and asks
/// again, with a growing gap, for at least [`ShowRetry::AT_LEAST`]. The
/// journal and the sign-in safety net stay until it is seen. False if it
/// never was. Each look holds the instance lock, so a dock that starts
/// meanwhile is not undone; once one runs, the taskbar is its to manage.
fn wait_until_seen(reason: &str) -> Outcome {
    log(&format!(
        "{reason}; the taskbar is not on screen yet; the journal and the sign-in \
         safety net stay until it is"
    ));
    let mut retry = ShowRetry::default();
    let mut asked = 0u32;
    while let Some(gap) = retry.next_gap() {
        std::thread::sleep(gap);
        let held = match instance::claim_within(BRIEF_HOLDER) {
            Ok(Some(lock)) => Some(lock),
            Ok(None) => {
                log("a copy started before the taskbar was seen; it manages the taskbar now");
                return Outcome::DockRunning;
            }
            Err(_) => None,
        };
        let seen = guard().seen_now();
        drop(held);
        if seen {
            log(&format!(
                "{reason}; the taskbar is on screen after {} ms more (asked again {asked} times)",
                retry.waited().as_millis()
            ));
            return Outcome::Done;
        }
        asked += 1;
        if asked.is_power_of_two() {
            log(&format!(
                "{reason}; the taskbar is still not on screen after {} ms more; asked again",
                retry.waited().as_millis()
            ));
        }
    }
    log(&format!(
        "ERROR: {reason}; the taskbar was not seen on screen in {} s; the journal and the \
         sign-in safety net stay, so the next start or sign-in shows it",
        retry.waited().as_secs()
    ));
    Outcome::Failed
}

/// Puts back what else Kaleo itself changed, unless a dock is running again:
/// Do Not Disturb, and beside it a Scene's wallpaper. Runs once the taskbar
/// is back, or was tried for its whole minute: the taskbar matters most and
/// never waits on these. Each has its own helper, so one that Windows
/// doesn't answer holds up neither the other nor the watchdog, which waits
/// at most `wait` for both.
fn restore_the_rest_unless_running(reason: &str, wait: Duration) {
    if app_is_running() {
        return;
    }
    std::thread::scope(|both| {
        both.spawn(|| crate::wallpaper::ask(reason, wait));
        restore_quiet(reason, wait);
    });
}

/// Applies the exit rule to Do Not Disturb (Kaleo's own automatic change
/// is put back, a switch by hand stays; `taskbar_guard::quiet`).
///
/// The call runs in a helper (this program, `--quiet-restore-after-end`),
/// waited for at most `wait`: a helper Windows hasn't answered yet finishes
/// on its own after the watchdog has ended.
///
/// The instance lock is not held while the helper runs: Windows can take
/// minutes to answer, and a dock the user starts meanwhile must start. The
/// helper checks again once its turn has come and leaves the setting to a
/// dock that started (`quiet_call`).
fn restore_quiet(reason: &str, wait: Duration) {
    let begun = std::time::Instant::now();
    let answer = std::env::current_exe()
        .map_err(|err| err.to_string())
        .and_then(|exe| QuietAnswer::ask(&exe, QuietCall::RestoreAfterEnd, wait));
    let ms = begun.elapsed().as_millis();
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
fn verify_with_peek(reason: &str, rest_wait: Duration) -> Outcome {
    let peek = std::thread::Builder::new()
        .name("peek".to_owned())
        .spawn(|| peek_primary(PEEK_FOR));
    restore_the_rest_unless_running(reason, rest_wait);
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
fn verify_restore() -> Outcome {
    let mut settle = Settle::default();
    let mut delay = settle.delay();
    loop {
        std::thread::sleep(delay);
        let held_lock = match instance::claim_within(BRIEF_HOLDER) {
            Ok(Some(lock)) => Some(lock),
            Ok(None) => {
                log("a copy started before the restore was verified; it verifies it");
                return Outcome::DockRunning;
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
            Ok(Verify::NotShown) => {
                log("WARNING: the taskbar is not on screen; asked again, not verified yet");
                false
            }
            Ok(Verify::Unreadable) => {
                log("WARNING: the taskbar journal can't be read just now; auto-hide left as it is");
                false
            }
            // Already verified, or a dock hid the taskbar again.
            Ok(Verify::Clean) => return Outcome::Done,
            // Holding the restores' turn and the instance lock, a hidden
            // journal can only be a dock's that ended since: not verified.
            Ok(Verify::Hidden) => return Outcome::Failed,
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
                        Outcome::Done
                    }
                    Err(err) => {
                        log(&format!("ERROR: could not finish the restore: {err}"));
                        Outcome::Failed
                    }
                };
            }
            SettleStep::GiveUp => {
                log(
                    "ERROR: Windows kept changing auto-hide back; the journal stays so the \
                     next start and the sign-in safety net put the user's setting back again",
                );
                return Outcome::Failed;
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
    /// The Do Not Disturb journal: "missing", "present", "corrupt" or
    /// "unreadable".
    quiet_journal: &'static str,
    /// Whether a Scene's wallpaper is still to be put back.
    wallpaper_owed: bool,
}

fn print_status() -> ExitCode {
    let journal = match JournalStore::in_dir(&paths::data_dir()).read() {
        JournalRead::Missing => "missing",
        JournalRead::Valid(journal) if journal.restored => "restored",
        JournalRead::Valid(_) => "present",
        JournalRead::Corrupt => "corrupt",
        JournalRead::Unreadable => "unreadable",
    };
    let quiet_journal = match QuietStore::in_dir(&paths::data_dir()).read() {
        QuietRead::Missing => "missing",
        QuietRead::Valid(_) => "present",
        QuietRead::Corrupt => "corrupt",
        QuietRead::Unreadable => "unreadable",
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
        quiet_profile: shell_quiet(QuietCall::Read).profile().ok(),
        quiet_journal,
        wallpaper_owed: wallpaper::owes(&wallpaper::journal_dir()),
    };
    match serde_json::to_string(&status) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taskbar_guard::Journal;

    #[test]
    fn a_start_with_the_taskbar_on_screen_gets_the_long_limit() {
        assert_eq!(start_limit(JournalRead::Missing), START_LIMIT);
        assert_eq!(
            start_limit(JournalRead::Valid(Journal::restored(false))),
            START_LIMIT
        );
        assert_eq!(START_LIMIT.as_secs(), 60);
    }

    #[test]
    fn a_start_with_the_taskbar_left_hidden_gets_the_short_limit() {
        for read in [
            JournalRead::Valid(Journal::new(false)),
            JournalRead::Valid(Journal::new(true)),
            JournalRead::Corrupt,
            JournalRead::Unreadable,
        ] {
            assert_eq!(start_limit(read), START_LIMIT_TASKBAR_HIDDEN, "{read:?}");
        }
        assert_eq!(START_LIMIT_TASKBAR_HIDDEN, Duration::from_secs(20));
    }
}
