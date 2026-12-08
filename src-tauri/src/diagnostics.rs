//! Builds the "Copy diagnostics" report and puts it on the clipboard.

use kaleo_core::diagnostics::{Section, render};
use kaleo_core::settings::SettingsStore;
use tauri::{AppHandle, Runtime};

const LOG_LINES: usize = 200;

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
    ]
}

pub fn copy_to_clipboard<R: Runtime>(app: &AppHandle<R>) {
    let profile = std::env::var("USERPROFILE").ok();
    let text = render(&sections(app), profile.as_deref());
    match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
        Ok(()) => tracing::info!("diagnostics copied"),
        Err(err) => tracing::warn!(%err, "could not copy diagnostics"),
    }
}
