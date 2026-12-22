//! The apps the Start menu lists, for Quick launcher, Search and Screen
//! time: their names, their icons, and opening one. The dock knows an app
//! by its program or its own id; here both lead to the same entry.
#![cfg(windows)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::search::fold;
use kaleo_core::win::apps::{ClickInput, shell};
use tracing::{info, warn};

use super::com::Com;

/// An app installed since the list was read shows up after this long.
const AGAIN: Duration = Duration::from_mins(5);
/// Drawn at up to 30, on a screen at up to 200%.
const ICON_PX: u32 = 64;

pub struct App {
    pub id: String,
    pub name: String,
    pub folded: String,
    /// Windows' name for it, in `shell:AppsFolder`.
    entry: String,
}

pub struct Apps {
    pub all: Vec<App>,
    by_key: HashMap<String, usize>,
    at: Instant,
}

static APPS: Mutex<Option<Arc<Apps>>> = Mutex::new(None);

impl Apps {
    fn of(found: Vec<shell::StartApp>) -> Self {
        let mut by_key = HashMap::new();
        let mut by_exe: HashMap<String, Vec<usize>> = HashMap::new();
        let mut all = Vec::with_capacity(found.len());
        for (at, app) in found.into_iter().enumerate() {
            let id = format!("aumid:{}", app.app_id.to_lowercase());
            by_key.insert(id.clone(), at);
            if let Some(exe) = &app.exe {
                let key = format!("path:{}", exe.to_string_lossy().to_lowercase());
                by_exe.entry(key).or_default().push(at);
            }
            all.push(App {
                id,
                folded: fold(&app.name),
                name: app.name,
                entry: app.app_id,
            });
        }
        // Several apps can share a program (a browser's web apps): only a
        // single match is sure.
        for (key, entries) in by_exe {
            if let [only] = entries.as_slice() {
                by_key.entry(key).or_insert(*only);
            }
        }
        Self {
            all,
            by_key,
            at: Instant::now(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&App> {
        self.all.get(*self.by_key.get(key)?)
    }

    /// The one id of the app the dock knows as `key`.
    pub fn id<'a>(&'a self, key: &'a str) -> &'a str {
        self.get(key).map_or(key, |app| &app.id)
    }
}

/// The list; read anew when it is old. It can take a moment.
pub fn apps() -> Arc<Apps> {
    let mut kept = APPS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(apps) = kept.as_ref().filter(|apps| apps.at.elapsed() < AGAIN) {
        return Arc::clone(apps);
    }
    let _com = Com::enter();
    let started = Instant::now();
    let apps = Arc::new(Apps::of(shell::start_apps()));
    let ms = started.elapsed().as_millis();
    info!(apps = apps.all.len(), ms, "launch: list read");
    *kept = Some(Arc::clone(&apps));
    apps
}

/// The program of an app the Start menu doesn't list, if the dock or Screen
/// time has seen it.
fn program(id: &str) -> Option<PathBuf> {
    let path = id.strip_prefix("path:")?;
    let in_dock = crate::ipc::APPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|app| app.key == id);
    let path = PathBuf::from(path);
    ((in_dock || super::usage::knows(id)) && path.is_file()).then_some(path)
}

/// The app's icon, as a `data:` URL.
pub fn icon(id: &str) -> Option<String> {
    let apps = apps();
    let _com = Com::enter();
    let name = match apps.get(id) {
        Some(app) => format!(r"shell:AppsFolder\{}", app.entry),
        None => program(id)?.to_string_lossy().into_owned(),
    };
    let png = shell::icon_png(&[name], ICON_PX)?;
    let text = crate::apps::base64(&png);
    Some(format!("data:image/png;base64,{text}"))
}

/// Brings the app to the front, or starts it. Only an app Windows lists or
/// this PC has shown has an id.
pub fn open(id: &str) {
    let apps = apps();
    let running = crate::ipc::APPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|app| !app.windows.is_empty() && apps.id(&app.key) == id)
        .map(|app| (app.key.clone(), app.active));
    if let Some((key, active)) = running {
        // A click on the app in front would minimize it.
        if !active {
            let click = ClickInput {
                ctrl: true,
                seen_running: true,
                ..ClickInput::default()
            };
            crate::apps::press(key, click);
        }
        return;
    }
    let _com = Com::enter();
    let started = if let Some(app) = apps.get(id) {
        shell::open(&format!(r"shell:AppsFolder\{}", app.entry), None, false)
    } else if let Some(path) = program(id) {
        shell::open(&path.to_string_lossy(), path.parent(), false)
    } else {
        return;
    };
    if let Err(err) = started {
        warn!(%err, "launch: not started");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, id: &str, exe: &str) -> shell::StartApp {
        shell::StartApp {
            name: name.into(),
            app_id: id.into(),
            exe: (!exe.is_empty()).then(|| exe.into()),
        }
    }

    #[test]
    fn the_docks_keys_lead_to_the_same_app() {
        let apps = Apps::of(vec![
            app("Figma", "Figma.Desktop", r"C:\Apps\Figma.exe"),
            app("Mail", "Edge._mail", r"C:\Edge\proxy.exe"),
            app("Maps", "Edge._maps", r"C:\Edge\proxy.exe"),
        ]);
        assert_eq!(apps.id(r"path:c:\apps\figma.exe"), "aumid:figma.desktop");
        assert_eq!(apps.id("aumid:figma.desktop"), "aumid:figma.desktop");
        // Two apps in one program: neither is sure.
        assert_eq!(
            apps.id(r"path:c:\edge\proxy.exe"),
            r"path:c:\edge\proxy.exe"
        );
    }
}
