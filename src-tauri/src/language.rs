//! The tray's input language tile at run time (`kaleo_core::language`):
//! the installed keyboard layouts and the one the app in front types in,
//! read when Windows says a window came to the front or the input
//! language changed. Nothing is polled, and Kaleo installs, removes and
//! reorders nothing: it shows Windows' own list and asks the app in front
//! to switch.

use std::sync::{Mutex, MutexGuard, PoisonError};

use kaleo_core::language::View;
use kaleo_core::win::apps::shell;
use kaleo_core::win::language::{Reader, Watch};
use tauri::AppHandle;
use tracing::{info, warn};

struct Run {
    app: AppHandle,
    /// How the pages hear the layouts or the active one changed.
    tell: fn(&AppHandle, View),
    reader: Reader,
    /// What the pages were last told.
    told: View,
    /// Held so the watch lives as long as the app; never read.
    #[allow(dead_code, reason = "held for its life, not read")]
    watch: Option<Watch>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

fn run() -> MutexGuard<'static, Option<Run>> {
    RUN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts following the input language. `tell` is how the pages hear a
/// change. Called once at start-up.
pub fn start(app: &AppHandle, tell: fn(&AppHandle, View)) {
    *run() = Some(Run {
        app: app.clone(),
        tell,
        reader: Reader::default(),
        told: View::default(),
        watch: None,
    });
    look();
    let watch = Watch::start(Box::new(look));
    if watch.is_none() {
        warn!("language: no watch; the tile shows the language at start and does not follow it");
    }
    if let Some(run) = run().as_mut() {
        run.watch = watch;
    }
}

/// Reads the layouts and tells the pages if anything changed.
fn look() {
    let told = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        let view = run.reader.read();
        if view == run.told {
            return;
        }
        run.told = view.clone();
        (run.app.clone(), run.tell, view)
    };
    // How many, and whether one is active: no names.
    info!(
        layouts = told.2.layouts.len(),
        active = told.2.active.is_some(),
        "language: input language changed"
    );
    (told.1)(&told.0, told.2);
}

/// The layouts now, for a page that loads.
pub fn view() -> View {
    run()
        .as_ref()
        .map(|run| run.told.clone())
        .unwrap_or_default()
}

/// The user picked layout `id` in the list: the app in front is asked to
/// type in it. Only a layout Windows listed is asked for. The tile
/// follows when Windows says the language changed.
pub fn switch(id: u32) {
    let mut guard = run();
    let Some(run) = guard.as_mut() else {
        return;
    };
    if run.told.layouts.iter().any(|layout| layout.id == id) {
        run.reader.switch(id);
    } else {
        warn!("language: a layout Windows does not list was asked for");
    }
}

/// Windows' own language settings. Off the calling thread: the shell can
/// take a moment.
pub fn open_settings() {
    std::thread::spawn(|| {
        if let Err(err) = shell::open("ms-settings:regionlanguage", None, false) {
            warn!(%err, "language: Windows' language settings did not open");
        }
    });
}
