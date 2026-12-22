//! The keyboard shortcut that takes focus to the dock (Win+Alt+D, or
//! Ctrl+Win+Alt+D where Windows keeps Win+Alt+D for its clock): the dock
//! comes to the front and focus lands on the app in front, else the first
//! app, so the arrow keys and Enter work at once.
//!
//! And the taskbar's own shortcuts, taken over while the dock stands in for
//! the taskbar (`kaleo_core::shortcuts`): Win+1 to Win+0 act on the dock's
//! apps, Win+T and Win+B give the dock the keyboard. Given back to Windows
//! before the taskbar comes back.

use std::sync::{Mutex, OnceLock};

use kaleo_core::shortcuts::{AppKeys, Shortcut};
use kaleo_core::win::shortcut_keys::KeyHook;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tracing::{info, warn};

use crate::dock;
use crate::ipc::{APPS, FocusApps, KeysTo, KeysToDock};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The keyboard hook, while the dock has the taskbar's shortcuts.
static KEYS: Mutex<Option<KeyHook>> = Mutex::new(None);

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

/// The dock has taken the taskbar's place: the taskbar's shortcuts act on
/// the dock from now on. Main thread.
pub fn take_keys(app: &AppHandle) {
    let mut keys = KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if keys.is_some() {
        return;
    }
    let handle = app.clone();
    *keys = KeyHook::install(move |shortcut| {
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || pressed(&app, shortcut));
    });
    if keys.is_some() {
        info!("shortcuts: Win+1 to Win+0, Win+T and Win+B act on the dock");
    }
}

/// The taskbar's shortcuts go back to Windows. Before the taskbar is put
/// back, on every orderly ending.
pub fn give_back_keys() {
    let hook = KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    drop(hook);
}

/// A taskbar shortcut, on the main thread. A hidden dock comes back for
/// each, and an open menu or panel closes, as the taskbar's do.
fn pressed(app: &AppHandle, shortcut: Shortcut) {
    crate::menu::close_now();
    crate::panel::close_now();
    dock::shortcut();
    match shortcut {
        Shortcut::App {
            slot,
            how: AppKeys::Menu,
        } => {
            let key = usize::from(slot).checked_sub(1).and_then(|at| {
                APPS.lock()
                    .ok()
                    .and_then(|apps| apps.get(at).map(|app| app.key.clone()))
            });
            let result = if key.is_some() {
                "app menu"
            } else {
                "no app in that slot"
            };
            info!(slot, how = ?AppKeys::Menu, result, "shortcuts: Win+N");
            if let Some(key) = key {
                keys_to_dock(app, KeysTo::AppMenu(key));
            }
        }
        Shortcut::App { slot, how } => crate::apps::shortcut(slot, how),
        Shortcut::Apps => {
            info!("shortcuts: Win+T");
            keys_to_dock(app, KeysTo::NextApp);
        }
        Shortcut::Tray => {
            info!("shortcuts: Win+B");
            keys_to_dock(app, KeysTo::Tray);
        }
    }
}

/// The dock takes the keyboard and its page puts focus on `to`.
fn keys_to_dock(app: &AppHandle, to: KeysTo) {
    let Some(window) = app.get_webview_window(dock::LABEL) else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    if !kaleo_core::win::popup::take_foreground(hwnd) {
        warn!("shortcuts: Windows kept another window in front");
        return;
    }
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "shortcuts: could not focus the dock");
        return;
    }
    if let Err(err) = KeysToDock(to).emit_to(app, dock::LABEL) {
        warn!(%err, "shortcuts: could not tell the dock");
    }
}
