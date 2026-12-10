//! Wires the apps service (`kaleo_core::win::apps`) to the dock: keeps the
//! IPC copy of the apps current, tells the UI, saves pins, and builds each
//! app's right-click menu.
//!
//! The service starts with the watchdog, before the dock window exists, so
//! its first list is usually ready when the UI asks for it.

use std::sync::OnceLock;
use std::time::Duration;

use kaleo_core::apps::{AppsSettings, PinnedApp};
use kaleo_core::settings::{LoadOutcome, SettingsStore};
use kaleo_core::win::apps::{AppMenu, AppView, AppsService, Command, Listener};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{info, warn};

use crate::ipc::{APPS, AppIcon, AppIconsAdded, AppsChanged, DockAppInfo, DockWindowInfo, ICONS};
use crate::menu::Entry;

static SERVICE: OnceLock<AppsService> = OnceLock::new();
static HANDLE: OnceLock<AppHandle> = OnceLock::new();

/// How long a right-click waits for the app's recent files.
const MENU_WAIT: Duration = Duration::from_millis(400);
const LAUNCH: u32 = 1;
const PIN: u32 = 2;
const UNPIN: u32 = 3;
const CLOSE: u32 = 4;
/// Recent file `n` is item `RECENT + n`.
const RECENT: u32 = 100;

/// Starts the service. Never fails the app: without it the dock shows no
/// apps, and the log says why.
pub fn start(settings: &AppsSettings, icon_px: u32) {
    #[cfg(feature = "bench")]
    if crate::bench::no_apps() {
        return;
    }
    let listener = Listener {
        apps: Box::new(|views| {
            let apps: Vec<DockAppInfo> = views.into_iter().map(info).collect();
            if let Ok(mut current) = APPS.lock() {
                current.clone_from(&apps);
            }
            if let Some(app) = HANDLE.get() {
                let _ = AppsChanged(apps).emit(app);
                crate::preview::apps_changed();
            }
        }),
        icons: Box::new(|icons| {
            let icons: Vec<AppIcon> = icons
                .into_iter()
                .map(|(key, png)| AppIcon {
                    key,
                    url: format!("data:image/png;base64,{}", base64(&png)),
                })
                .collect();
            if let Ok(mut current) = ICONS.lock() {
                current.retain(|icon| !icons.iter().any(|new| new.key == icon.key));
                current.extend(icons.iter().cloned());
            }
            if let Some(app) = HANDLE.get() {
                let _ = AppIconsAdded(icons).emit(app);
            }
        }),
        pins: Box::new(save_pins),
    };
    match AppsService::start(
        settings.pinned.clone(),
        !settings.imported_taskbar_pins,
        icon_px,
        listener,
    ) {
        Ok(service) => {
            let _ = SERVICE.set(service);
        }
        Err(err) => warn!(%err, "apps service failed to start; the dock shows no apps"),
    }
}

/// From now on, changes are sent to the UI too.
pub fn attach(app: &AppHandle) {
    let _ = HANDLE.set(app.clone());
}

fn send(command: Command) {
    if let Some(service) = SERVICE.get() {
        service.send(command);
    }
}

pub fn click(key: String) {
    send(Command::Click(key));
}

/// The Start button. Without the apps service (it failed to start), the
/// Windows key is pressed straight away.
pub fn open_start() {
    if let Some(service) = SERVICE.get() {
        service.send(Command::Start);
    } else if !kaleo_core::win::start::toggle_start_menu() {
        warn!("Windows did not take the Start key press");
    }
}

pub fn launch(key: String) {
    send(Command::Launch(key));
}

/// Brings one window forward. `id` is its handle as the UI got it.
pub fn focus_window(id: &str) {
    if let Ok(hwnd) = id.parse() {
        send(Command::FocusWindow(hwnd));
    }
}

/// Asks one window to close.
pub fn close_window(id: &str) {
    if let Ok(hwnd) = id.parse() {
        send(Command::CloseWindow(hwnd));
    }
}

/// The pins in the settings file changed (saved by us, or edited by hand).
pub fn set_pins(pins: Vec<PinnedApp>) {
    send(Command::SetPins(pins));
}

pub fn set_icon_px(px: u32) {
    send(Command::SetIconSize(px));
}

fn info(view: AppView) -> DockAppInfo {
    DockAppInfo {
        key: view.key,
        name: view.name,
        pinned: view.pinned,
        active: view.active,
        attention: view.attention,
        starting: view.starting,
        windows: view
            .windows
            .into_iter()
            .map(|window| DockWindowInfo {
                id: window.id.to_string(),
                title: window.title,
                minimized: window.minimized,
            })
            .collect(),
    }
}

/// Saves pinned apps, keeping everything else in the file. A file from a
/// newer Kaleo Dock is never overwritten.
fn save_pins(pins: Vec<PinnedApp>) {
    let store = SettingsStore::in_dir(&taskbar_guard::paths::data_dir());
    let (mut settings, outcome) = match store.read() {
        Ok(settings) => (settings, LoadOutcome::Loaded),
        Err(_) => store.load(),
    };
    if let LoadOutcome::NewerVersionKept { version } = outcome {
        warn!(
            version,
            "pins not saved: the settings file is from a newer Kaleo Dock"
        );
        return;
    }
    settings.apps.pinned = pins;
    settings.apps.imported_taskbar_pins = true;
    match store.save(&settings) {
        Ok(()) => info!(count = settings.apps.pinned.len(), "pinned apps saved"),
        Err(err) => warn!(%err, "could not save the pinned apps"),
    }
}

/// Opens an app's menu: recent files (where Windows keeps them for it),
/// the app itself to start another copy, pin or unpin, and close. Call it
/// off the IPC callback: it waits for the apps service.
pub fn open_menu(app: &AppHandle, key: &str) {
    let Some(service) = SERVICE.get() else {
        return;
    };
    let key = key.to_owned();
    let Some(Some(menu)) = service.ask(|reply| Command::Menu(key, reply), MENU_WAIT) else {
        return;
    };
    let entries = menu_entries(&menu);
    let AppMenu { key, recent, .. } = menu;
    crate::menu::show(app, entries, move |chosen| {
        let command = match chosen {
            LAUNCH => Command::Launch(key),
            PIN => Command::Pin(key),
            UNPIN => Command::Unpin(key),
            CLOSE => Command::CloseApp(key),
            _ => {
                let Some(file) = chosen
                    .checked_sub(RECENT)
                    .and_then(|at| usize::try_from(at).ok())
                    .and_then(|at| recent.into_iter().nth(at))
                else {
                    return;
                };
                Command::OpenRecent(file.target)
            }
        };
        send(command);
    });
}

fn menu_entries(menu: &AppMenu) -> Vec<Entry> {
    let mut entries = Vec::new();
    if !menu.recent.is_empty() {
        entries.push(Entry::Heading("Recent".into()));
        entries.extend((RECENT..).zip(&menu.recent).map(|(id, file)| Entry::Item {
            id,
            label: file.name.clone(),
        }));
        entries.push(Entry::Separator);
    }
    entries.push(Entry::Item {
        id: LAUNCH,
        label: menu.name.clone(),
    });
    if menu.pinned {
        entries.push(Entry::Item {
            id: UNPIN,
            label: "Unpin from dock".into(),
        });
    } else if menu.can_pin {
        entries.push(Entry::Item {
            id: PIN,
            label: "Pin to dock".into(),
        });
    }
    if menu.windows > 0 {
        let label = if menu.windows == 1 {
            "Close window"
        } else {
            "Close all windows"
        };
        entries.push(Entry::Item {
            id: CLOSE,
            label: label.into(),
        });
    }
    entries
}

/// Standard base64 with padding, for `data:` URLs.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(
                    ALPHABET[usize::try_from((n >> shift) & 63).unwrap_or(0)],
                ));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFF, 0xEE]), "/+4=");
    }
}
