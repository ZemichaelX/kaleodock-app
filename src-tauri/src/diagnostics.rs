//! Builds the "Copy diagnostics" report and puts it on the clipboard.

use kaleo_core::diagnostics::{Section, render};
use kaleo_core::settings::SettingsStore;
use tauri::{AppHandle, Runtime};

const LOG_LINES: usize = 200;
const WATCHDOG_LOG_LINES: usize = 40;
const LOG_WRITTEN_WITHIN: std::time::Duration = std::time::Duration::from_millis(500);

#[cfg(windows)]
use crate::local::clipboard::put;

/// The app only runs on Windows; elsewhere it is only built for its tests.
#[cfg(not(windows))]
fn put(_: &str) -> Result<(), &'static str> {
    Err("no clipboard here")
}

fn sections<R: Runtime>(app: &AppHandle<R>) -> Vec<Section> {
    let data_dir = taskbar_guard::paths::data_dir();
    let package = app.package_info();
    let settings = std::fs::read_to_string(SettingsStore::in_dir(&data_dir).path())
        .unwrap_or_else(|err| format!("unreadable: {err}"));
    let log = taskbar_guard::logfile::tail(
        &taskbar_guard::paths::logs_dir().join("kaleo.log"),
        LOG_LINES,
    )
    .unwrap_or_else(|err| format!("unreadable: {err}"));
    // The watchdog's restores and auto-hide checks, which outlive the app.
    let watchdog_log = taskbar_guard::logfile::tail(
        &taskbar_guard::paths::logs_dir().join("watchdog.log"),
        WATCHDOG_LOG_LINES,
    )
    .unwrap_or_else(|err| format!("unreadable: {err}"));
    vec![
        Section {
            title: "App",
            body: format!(
                "{} {}\n{} {}",
                package.name,
                package.version,
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        },
        Section {
            title: "Taskbar",
            body: crate::taskbar_status(),
        },
        Section {
            title: "Settings",
            body: settings,
        },
        Section {
            title: "Log (last 200 lines)",
            body: log,
        },
        Section {
            title: "Watchdog log (last 40 lines)",
            body: watchdog_log,
        },
    ]
}

/// Gathers and copies the diagnostics on a thread of its own: reading the
/// logs waits on the disk, and taking over the clipboard on the app that
/// held it, neither of which may freeze the dock.
pub fn copy_to_clipboard<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    let copying = std::thread::Builder::new()
        .name("diagnostics".into())
        .spawn(move || {
            // The lines logged up to the click are in the file first.
            crate::logging::flush(LOG_WRITTEN_WITHIN);
            let profile = std::env::var("USERPROFILE").ok();
            let text = render(&sections(&app), profile.as_deref());
            match put(&text) {
                Ok(()) => tracing::info!("diagnostics copied"),
                Err(err) => tracing::warn!(%err, "could not copy diagnostics"),
            }
        });
    if let Err(err) = copying {
        tracing::warn!(%err, "could not copy diagnostics");
    }
}
