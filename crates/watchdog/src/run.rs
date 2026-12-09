//! Windows side of the watchdog.

use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use serde::Serialize;
use taskbar_guard::logfile::RotatingFile;
use taskbar_guard::windows::process::WatchedProcess;
use taskbar_guard::windows::{RunOnceRecovery, WindowsShell, app_is_running, instance};
use taskbar_guard::{GuardError, JournalRead, JournalStore, TaskbarGuard, TaskbarShell, paths};
use windows::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS,
};

use crate::{Command, RESTORE_ATTEMPTS, RESTORE_RETRY_DELAY_MS};

/// Watchdog log: small, it only records restores.
const LOG_MAX_BYTES: u64 = 128 * 1024;

pub fn execute(command: Command) -> ExitCode {
    match command {
        Command::Spawn { pid, created } => spawn_watcher(pid, created),
        Command::Watch { pid, created } => watch(pid, created),
        Command::Restore => restore_unless_running("restore requested"),
        Command::Status => print_status(),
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

fn watch(pid: u32, created: u64) -> ExitCode {
    let Some(app) = WatchedProcess::open(pid, created) else {
        // The app is already gone. Restore anyway: that is our whole job.
        return restore_unless_running("app ended before the watch began");
    };
    if !app.wait_for_exit() {
        log("waiting on the app failed, restoring to be safe");
    }
    drop(app);
    restore_unless_running("app ended")
}

/// Restores the taskbar unless a Kaleo Dock instance is running: a new
/// instance owns the taskbar state and restoring would undo its hide. Each
/// attempt holds the instance lock, so a copy that starts meanwhile waits
/// for the restore to finish instead of having its hide undone.
fn restore_unless_running(reason: &str) -> ExitCode {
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
                return ExitCode::SUCCESS;
            }
            Err(GuardError::ShellUnavailable) if attempt < RESTORE_ATTEMPTS => {
                std::thread::sleep(Duration::from_millis(RESTORE_RETRY_DELAY_MS));
            }
            Err(err) => {
                // The sign-in safety net stays armed and retries next time.
                log(&format!("{reason}; restore failed: {err}"));
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::FAILURE
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    shell_running: bool,
    primary_taskbar_visible: Option<bool>,
    autohide: Option<bool>,
    journal: &'static str,
    app_running: bool,
}

fn print_status() -> ExitCode {
    let journal = match JournalStore::in_dir(&paths::data_dir()).read() {
        JournalRead::Missing => "missing",
        JournalRead::Valid(_) => "present",
        JournalRead::Corrupt => "corrupt",
    };
    let status = Status {
        shell_running: taskbar_guard::windows::primary_taskbar().is_some(),
        primary_taskbar_visible: taskbar_guard::windows::primary_taskbar_visible(),
        autohide: WindowsShell.is_autohide().ok(),
        journal,
        app_running: app_is_running(),
    };
    match serde_json::to_string(&status) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}
