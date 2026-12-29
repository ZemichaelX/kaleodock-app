//! The app's side of an update on Windows; see the parent module.

use std::io::Read as _;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kaleo_core::update::{GUARD_ARG, LOOK_EVERY, Outcome, Patience, UpdateError, Updates, guard};
use tauri::{AppHandle, Url};
use tauri_specta::Event;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep, timeout_at};
use tracing::{error, info, warn};

use super::{UpdateChanged, UpdateFailure, UpdatePhase, UpdateRefusal, UpdateView, request};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// Well clear of a sign-in, when everything starts at once. As long after
/// "Check for updates" is turned on, in case it was only tried out.
const FIRST_LOOK: Duration = Duration::from_mins(2);
const DOWNLOAD_WITHIN: Duration = Duration::from_mins(20);

static APP: OnceLock<AppHandle> = OnceLock::new();
static PHASE: Mutex<UpdatePhase> = Mutex::new(UpdatePhase::Waiting);
/// Why the last restart to update could not begin.
static REFUSAL: Mutex<Option<UpdateRefusal>> = Mutex::new(None);
/// One look at a time.
static LOOKING: AtomicBool = AtomicBool::new(false);
/// One hand-over at a time: asking the installer takes a moment, in which
/// the button can be pressed again.
static RESTARTING: AtomicBool = AtomicBool::new(false);
static TURNED_ON: Notify = Notify::const_new();

/// Where updates come from and the key they are signed with; `None` in a
/// build the owner hasn't turned them on for.
fn source() -> Option<(Url, &'static str)> {
    let url = option_env!("KALEO_UPDATE_URL").filter(|url| !url.is_empty())?;
    let key = option_env!("KALEO_UPDATE_PUBLIC_KEY").filter(|key| !key.is_empty())?;
    let address = request::address(url);
    if address.is_none() {
        warn!("update: KALEO_UPDATE_URL isn't a plain https address, so updates are off");
    }
    Some((address?, key))
}

fn updates() -> Updates {
    Updates::in_dir(&taskbar_guard::paths::data_dir())
}

fn phase() -> UpdatePhase {
    *PHASE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads the notes in the data folder: off the main thread.
pub fn view() -> UpdateView {
    if source().is_none() {
        return UpdateView::default();
    }
    let updates = updates();
    let version = updates.ready(CURRENT);
    let phase = match phase() {
        UpdatePhase::Refused => UpdatePhase::Refused,
        _ if version.is_some() => UpdatePhase::Ready,
        phase => phase,
    };
    UpdateView {
        phase,
        refusal: (phase == UpdatePhase::Refused)
            .then(|| *REFUSAL.lock().unwrap_or_else(PoisonError::into_inner))
            .flatten(),
        version,
        failed: updates.failed().map(|failed| UpdateFailure {
            version: failed.version,
            installed: failed.installed,
        }),
    }
}

fn set(phase: UpdatePhase) {
    *PHASE.lock().unwrap_or_else(PoisonError::into_inner) = phase;
    if let Some(app) = APP.get()
        && let Err(err) = UpdateChanged(view()).emit_to(app, crate::settings_window::LABEL)
    {
        warn!(%err, "update: the page wasn't told");
    }
}

/// The version that waits for a restart, for the dock's menu.
pub fn ready() -> Option<String> {
    source().and_then(|_| updates().ready(CURRENT))
}

/// Looks by itself from two minutes from now on, while the setting is on, and
/// at most once a day however often the dock starts.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    tauri::async_runtime::spawn(async {
        sleep(FIRST_LOOK).await;
        // The guard of an update that just finished has let go by now.
        let _ = tauri::async_runtime::spawn_blocking(|| updates().tidy(CURRENT)).await;
        if source().is_none() {
            return;
        }
        let mut next = Instant::now();
        loop {
            if timeout_at(next, TURNED_ON.notified()).await.is_ok() {
                next = next.min(Instant::now() + FIRST_LOOK);
                continue;
            }
            let wait = tauri::async_runtime::spawn_blocking(wait_to_look)
                .await
                .unwrap_or(LOOK_EVERY);
            if wait.is_zero() {
                look().await;
            }
            next = Instant::now() + if wait.is_zero() { LOOK_EVERY } else { wait };
        }
    });
}

/// "Check for updates" was turned on: if a look is due, it is two minutes
/// away.
pub fn turned_on() {
    TURNED_ON.notify_one();
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|now| i64::try_from(now.as_millis()).ok())
        .unwrap_or(0)
}

/// How long until the app may look by itself; zero: now, and that is noted.
fn wait_to_look() -> Duration {
    let on = crate::settings_write::read().is_ok_and(|settings| settings.updates.check);
    if !on {
        return LOOK_EVERY;
    }
    let now = now_ms();
    let wait = updates().until_next_look(now);
    if wait.is_zero()
        && let Err(err) = updates().looked(now)
    {
        // The next start wouldn't know of it, and would look again.
        warn!(%err, "update: no look, since it can't be noted");
        return LOOK_EVERY;
    }
    wait
}

/// "Check now". It counts as the day's look.
pub async fn look_now() {
    let noted = tauri::async_runtime::spawn_blocking(|| updates().looked(now_ms())).await;
    if let Ok(Err(err)) = noted {
        warn!(%err, "update: this look isn't noted");
    }
    look().await;
}

/// Looks for a newer version, and downloads it if there is one.
async fn look() {
    let Some((url, key)) = source() else {
        return;
    };
    let Some(app) = APP.get() else {
        return;
    };
    if LOOKING.swap(true, Ordering::SeqCst) {
        return;
    }
    set(UpdatePhase::Looking);
    let phase = match fetch(app, url, key).await {
        Ok(true) => UpdatePhase::Ready,
        Ok(false) => UpdatePhase::Latest,
        Err(err) => {
            warn!(%err, "update: no answer, or not one that can be used");
            UpdatePhase::Unreachable
        }
    };
    LOOKING.store(false, Ordering::SeqCst);
    set(phase);
}

/// Whether an update is ready now.
async fn fetch(
    app: &AppHandle,
    url: Url,
    key: &'static str,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let found = request::updater(app, url, key)?.check().await?;
    let Some(mut update) = found else {
        info!("update: this is the latest version");
        return Ok(false);
    };
    let version = update.version.clone();
    if updates().ready(CURRENT).as_ref() == Some(&version) {
        return Ok(true);
    }
    if !updates().wanted(&version, CURRENT) {
        info!(version, "update: this one didn't start before; left alone");
        return Ok(false);
    }
    update.timeout = Some(DOWNLOAD_WITHIN);
    let installer = update.download(|_, _| {}, || {}).await?;
    let bytes = installer.len();
    let signature = update.signature.clone();
    let kept = version.clone();
    tauri::async_runtime::spawn_blocking(move || {
        updates().keep(&installer, &signature, key, &kept)
    })
    .await??;
    info!(version, bytes, "update: downloaded, waits for a restart");
    Ok(true)
}

/// Hands over to the guard and quits the normal way, so the taskbar is back
/// before the installer starts.
pub fn restart() {
    let (Some((_, key)), Some(app)) = (source(), APP.get()) else {
        return;
    };
    if RESTARTING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("update".into())
        .spawn(move || match hand_over(key) {
            Ok(()) => {
                info!("update: the guard waits; quitting");
                crate::quit(app);
            }
            Err(err) => {
                error!(%err, "update: not started");
                updates().give_up();
                *REFUSAL.lock().unwrap_or_else(PoisonError::into_inner) =
                    match err.downcast_ref::<UpdateError>() {
                        Some(UpdateError::NoRoom { missing_mb }) => {
                            Some(UpdateRefusal::NoRoom { mb: *missing_mb })
                        }
                        Some(UpdateError::Held) => Some(UpdateRefusal::Held),
                        _ => None,
                    };
                RESTARTING.store(false, Ordering::Release);
                set(UpdatePhase::Refused);
                // Asked for in the dock's menu, there is nowhere else to
                // read why nothing happened.
                crate::settings_window::open_about(app);
            }
        });
    if let Err(err) = spawned {
        RESTARTING.store(false, Ordering::Release);
        warn!(%err, "update: no thread to start it from");
    }
}

fn hand_over(key: &str) -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let updates = updates();
    let mut guard = updates.prepare(&exe, CURRENT, key)?;
    updates.can_install()?;
    let mut guard = guard.spawn()?;
    // Never closed by us: Windows closes it when this process is gone,
    // which is what the guard waits for.
    std::mem::forget(guard.stdin.take());
    Ok(())
}

/// This version's dock is on screen (or its license window, when the trial
/// is over): an update that led here is done.
pub fn started() {
    let spawned = std::thread::Builder::new()
        .name("update-started".into())
        .spawn(|| updates().started(CURRENT));
    if let Err(err) = spawned {
        // Here instead: the guard must hear of it, or it goes back.
        warn!(%err, "update: no thread to report from");
        updates().started(CURRENT);
    }
}

/// Runs as the guard when the arguments say so. Before anything else in
/// [`crate::app::run`]: a guard has no dock, no lock and no taskbar.
pub fn guard_from_args() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != GUARD_ARG {
        return None;
    }
    let program = std::path::PathBuf::from(args.next()?);
    let _ = crate::logging::init();
    let gone = dock_is_gone();
    let quit = |within| gone.recv_timeout(within).is_ok();
    let outcome = guard(&updates(), &program, Patience::default(), quit);
    info!(?outcome, "update: the guard is done");
    crate::logging::flush(crate::app::LAST_LINES_WITHIN);
    Some(match outcome {
        Outcome::Updated => ExitCode::SUCCESS,
        Outcome::RolledBack => ExitCode::from(1),
        Outcome::NothingDone => ExitCode::from(2),
    })
}

/// Hears of it when the dock's process is gone: our standard input ends
/// with it ([`hand_over`]).
fn dock_is_gone() -> mpsc::Receiver<()> {
    let (gone, wait) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        let _ = gone.send(());
    });
    wait
}
