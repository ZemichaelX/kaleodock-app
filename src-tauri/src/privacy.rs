//! The tray's "in use" dots at run time (`kaleo_core::privacy`): Windows'
//! record of which app uses the camera, the microphone or location is
//! read when Windows says it changed, a dot stays 3 s after the last app
//! lets go, and the dock's page hears each change.
//!
//! Nothing is polled: the watch waits on Windows' own change notice, and
//! the 3 s are one wait started when a sensor is let go. Nothing here
//! changes anything in Windows. App names are shown in the flyout and
//! never logged: the log counts dots.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kaleo_core::privacy::{Dots, Record, View};
use kaleo_core::win::apps::shell;
use kaleo_core::win::privacy::{Watch, windows_started};
use tauri::AppHandle;
use tracing::{info, warn};

struct Run {
    app: AppHandle,
    /// How the dock's page hears the dots changed.
    tell: fn(&AppHandle, View),
    dots: Dots,
    /// When this run of Windows started, in the records' time stamps: a
    /// record left open from before it shows no dot. Read once: the clock
    /// may be set later, the moment Windows started does not move.
    windows_started: u64,
    /// What the page was last told.
    told: View,
    /// A wait for a lingering dot to go is under way until this moment.
    waiting_until: Option<u64>,
    /// Held so the watch lives as long as the app; never read.
    #[allow(dead_code, reason = "held for its life, not read")]
    watch: Option<Watch>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

fn run() -> MutexGuard<'static, Option<Run>> {
    RUN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Starts following which sensors are in use. `tell` is how the dock's
/// page hears a change. Called once at start-up.
pub fn start(app: &AppHandle, tell: fn(&AppHandle, View)) {
    *run() = Some(Run {
        app: app.clone(),
        tell,
        dots: Dots::new(),
        windows_started: windows_started(),
        told: View::default(),
        waiting_until: None,
        watch: None,
    });
    // The watch reads once at once, then on each notice from Windows.
    let watch = Watch::start(Box::new(|records| read(&records)));
    if watch.is_none() {
        warn!("privacy: no watch; the tray shows no dots for sensors in use");
    }
    if let Some(run) = run().as_mut() {
        run.watch = watch;
    }
}

/// Windows' record as it is now.
fn read(records: &[Record]) {
    let now = now_ms();
    if let Some(run) = run().as_mut() {
        let since = run.windows_started;
        run.dots.read(records, since, now);
    }
    look(now);
}

/// Tells the page if the dots changed, and waits for the next lingering
/// dot to go if one lingers.
fn look(now: u64) {
    let (told, wait) = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        let view = run.dots.view(now);
        let told = (view != run.told).then(|| {
            run.told = view.clone();
            (run.app.clone(), run.tell, view)
        });
        // One wait per moment: a second look inside the same three
        // seconds starts no second wait for the same dot.
        let next = run.dots.next_change_ms(now);
        let wait = next.filter(|at| run.waiting_until != Some(*at));
        if next.is_none() {
            run.waiting_until = None;
        } else if let Some(at) = wait {
            run.waiting_until = Some(at);
        }
        (told, wait)
    };
    if let Some((app, tell, view)) = told {
        // Counts only: which sensor and which app are not for the log.
        info!(dots = view.rows.len(), "privacy: sensors in use changed");
        tell(&app, view);
    }
    if let Some(at) = wait {
        let spawned = std::thread::Builder::new()
            .name("privacy-linger".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(at.saturating_sub(now_ms()) + 20));
                look(now_ms());
            });
        if let Err(err) = spawned {
            warn!(%err, "privacy: a dot may stay until the next change");
        }
    }
}

/// The dots now, for the dock's page when it loads.
pub fn view() -> View {
    run()
        .as_ref()
        .map(|run| run.told.clone())
        .unwrap_or_default()
}

/// Windows' own privacy settings: a click on the dots. Off the calling
/// thread: the shell can take a moment.
pub fn open_settings() {
    std::thread::spawn(|| {
        if let Err(err) = shell::open("ms-settings:privacy", None, false) {
            warn!(%err, "privacy: Windows' privacy settings did not open");
        }
    });
}
