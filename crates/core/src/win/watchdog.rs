//! Starts the watchdog and keeps it running for the life of the app.
//!
//! The app and the watchdog watch each other through process handles:
//! each blocks in the kernel until the other ends, so it costs no CPU.

use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use std::sync::OnceLock;

use taskbar_guard::windows::process::{Settled, WatchedProcess, current_creation_time};
use tracing::{info, warn};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// Respawns allowed inside one window before we decide something is wrong
/// (antivirus killing it, a broken install) and stop hiding the taskbar.
const MAX_RESPAWNS: u32 = 5;
const RESPAWN_WINDOW: Duration = Duration::from_mins(1);

#[derive(Debug, thiserror::Error)]
pub enum WatchdogError {
    #[error("watchdog executable not found at {0}")]
    Missing(PathBuf),
    #[error("could not start the watchdog")]
    Spawn(#[source] std::io::Error),
    #[error("the watchdog did not report its process id")]
    NoPid,
    #[error("could not open the watchdog process")]
    Open,
    #[error("the thread starting the watchdog ended early")]
    Thread,
}

/// Starts a watcher through `kaleo-watchdog --spawn` and returns a handle to
/// the detached watcher it reports.
fn spawn(exe: &Path) -> Result<WatchedProcess, WatchdogError> {
    if !exe.is_file() {
        return Err(WatchdogError::Missing(exe.to_path_buf()));
    }
    let created = current_creation_time().ok_or(WatchdogError::NoPid)?;
    let mut middle = Command::new(exe)
        .args([
            "--spawn",
            &std::process::id().to_string(),
            &created.to_string(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(WatchdogError::Spawn)?;
    let mut line = String::new();
    if let Some(stdout) = middle.stdout.take() {
        let _ = BufReader::new(stdout).read_line(&mut line);
    }
    let _ = middle.wait();
    let pid: u32 = line.trim().parse().map_err(|_| WatchdogError::NoPid)?;
    WatchedProcess::open_fresh(pid).ok_or(WatchdogError::Open)
}

/// A watchdog whose first launch is under way on its own thread. Started as
/// soon as this copy holds the instance lock, so its two process launches
/// (and any antivirus scan of them) run while the dock window and WebView2
/// are created, not after.
#[derive(Debug)]
pub struct Starting {
    exe: PathBuf,
    first: JoinHandle<Result<WatchedProcess, WatchdogError>>,
    begun_at_ms: Option<u64>,
}

/// The word to the watchdog that this start is over ([`settled`]). Made
/// before the watchdog starts, so it is there when the watchdog looks.
static SETTLED: OnceLock<Option<Settled>> = OnceLock::new();

/// This start is over: the dock has drawn, or the app runs without one.
/// Until then the watchdog gives the start 60 s, 20 s if the taskbar was
/// left hidden (KD-065, KD-122): a start that
/// hangs, WebView2 never answering, must not leave the taskbar hidden
/// behind nothing. Calling it again does nothing more.
pub fn settled() {
    if let Some(Some(settled)) = SETTLED.get()
        && !settled.set()
    {
        warn!("watchdog: couldn't say the start is over; it may end this copy at its start limit");
    }
}

/// Starts launching the watchdog in the background and returns at once.
pub fn start(exe: PathBuf) -> std::io::Result<Starting> {
    let begun_at_ms = super::startup::process_age_ms();
    let made = SETTLED.get_or_init(Settled::create).is_some();
    if !made {
        warn!("watchdog: no start-over event; the watchdog won't time this start");
    }
    let first = {
        let exe = exe.clone();
        std::thread::Builder::new()
            .name("watchdog-start".into())
            .spawn(move || {
                let launched = spawn(&exe);
                super::startup::mark("watchdog_launched");
                info!(
                    at_ms = super::startup::process_age_ms(),
                    ok = launched.is_ok(),
                    "watchdog launched"
                );
                launched
            })?
    };
    Ok(Starting {
        exe,
        first,
        begun_at_ms,
    })
}

impl Starting {
    /// Runs for the life of the app, on a thread of its own: waits for the
    /// first watcher (usually up already), calls `on_ready(true)`, or
    /// `on_ready(false)` if it could not start, and `on_lost()` if the
    /// watcher keeps dying and we give up.
    pub fn supervise(self, on_ready: impl FnOnce(bool), on_lost: impl FnOnce()) {
        let first = self.first.join().unwrap_or(Err(WatchdogError::Thread));
        let mut watcher = match first {
            Ok(watcher) => {
                super::startup::mark("watchdog_running");
                info!(
                    begun_at_ms = self.begun_at_ms,
                    at_ms = super::startup::process_age_ms(),
                    "watchdog running"
                );
                on_ready(true);
                watcher
            }
            Err(err) => {
                warn!(%err, "watchdog failed to start");
                on_ready(false);
                return;
            }
        };
        let exe = self.exe;
        let mut window_start = Instant::now();
        let mut respawns = 0;
        loop {
            let _ = watcher.wait_for_exit();
            if window_start.elapsed() > RESPAWN_WINDOW {
                window_start = Instant::now();
                respawns = 0;
            }
            respawns += 1;
            if respawns > MAX_RESPAWNS {
                warn!("watchdog keeps ending; giving the taskbar back");
                on_lost();
                return;
            }
            warn!("watchdog ended unexpectedly, starting a new one");
            match spawn(&exe) {
                Ok(next) => watcher = next,
                Err(err) => {
                    warn!(%err, "watchdog restart failed; giving the taskbar back");
                    on_lost();
                    return;
                }
            }
        }
    }
}
