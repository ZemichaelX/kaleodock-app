//! The keyboard shortcut that takes focus to the dock (Win+Alt+D, or
//! Ctrl+Win+Alt+D where Windows keeps Win+Alt+D for its clock): the dock
//! comes to the front and focus lands on the app in front, else the first
//! app, so the arrow keys and Enter work at once.

use std::sync::OnceLock;

use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tracing::{info, warn};

use crate::dock;
use crate::ipc::FocusApps;

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Registers the shortcut. Done once, after the dock window exists.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Some(Ok(window)) = app
        .get_webview_window(dock::LABEL)
        .map(|window| window.hwnd())
    else {
        warn!("shortcut: no dock window");
        return;
    };
    let handle = app.clone();
    let got = kaleo_core::win::hotkey::listen(window, move |front| {
        if !front {
            warn!("shortcut: Windows kept another window in front");
            return;
        }
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || focus_dock(&app));
    });
    if let Some(shortcut) = got {
        info!(shortcut = shortcut.label, "shortcut: focuses the dock");
    } else {
        warn!("shortcut: Windows refused every dock shortcut; click the dock, then Tab");
    }
}

/// The dock is in front: a hidden dock comes back, and keyboard focus goes
/// into its page, then to an app.
fn focus_dock(app: &AppHandle) {
    crate::menu::close_now();
    crate::panel::close_now();
    dock::shortcut();
    let Some(window) = app.get_webview_window(dock::LABEL) else {
        return;
    };
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "shortcut: could not focus the dock");
        return;
    }
    if let Err(err) = FocusApps.emit_to(app, dock::LABEL) {
        warn!(%err, "shortcut: could not tell the dock");
    }
    info!("shortcut: dock focused");
}

/// A menu opened from the dock's keyboard closed without a choice: the
/// keyboard goes back to the dock, to the app it was on. Main thread.
pub fn refocus_dock() {
    let Some(window) = APP
        .get()
        .and_then(|app| app.get_webview_window(dock::LABEL))
    else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    if !kaleo_core::win::popup::take_foreground(hwnd) {
        warn!("shortcut: Windows kept the keyboard elsewhere");
        return;
    }
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "shortcut: could not focus the dock");
    }
}
