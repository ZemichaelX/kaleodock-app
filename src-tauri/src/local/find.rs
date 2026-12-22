//! What Search finds: apps, the user's own files by their name, and pages
//! of Windows Settings.
//!
//! The names of the files are read when someone starts to search and let go
//! two minutes after the last question. Nothing is written down and nothing
//! goes online; "Search the web" opens the browser with the words, at a
//! press.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use kaleo_core::search::{Named, best, fold};

/// The most names kept, and how deep the folders are followed.
const MOST: usize = 40_000;
const DEEP: usize = 8;
/// Of each kind.
const SHOWN: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    App,
    File,
    Folder,
    Setting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The app's id, the file's path or the page's name in the list below.
    pub id: String,
    pub name: String,
    /// The folder a file is in.
    pub place: Option<String>,
    pub kind: Kind,
}

struct Entry {
    folded: String,
    path: PathBuf,
    folder: bool,
}

impl Named for Entry {
    fn folded(&self) -> &str {
        &self.folded
    }
}

/// The user's files under `roots`, the nearest first. Folders that hide
/// themselves, and those a tool fills, are left out.
fn names(roots: &[PathBuf], most: usize) -> Vec<Entry> {
    let mut all: Vec<Entry> = Vec::new();
    let mut left: VecDeque<(PathBuf, usize)> = roots.iter().map(|root| (root.clone(), 0)).collect();
    while let Some((dir, depth)) = left.pop_front() {
        let Ok(files) = std::fs::read_dir(dir) else {
            continue;
        };
        for file in files.flatten() {
            if all.len() >= most {
                return all;
            }
            let name = file.file_name().to_string_lossy().into_owned();
            // Of the link itself: what it points to may be anywhere.
            let Ok(kind) = file.file_type() else { continue };
            if name.starts_with(['.', '~', '$']) || name == "desktop.ini" || kind.is_symlink() {
                continue;
            }
            let path = file.path();
            if roots.contains(&path) {
                continue;
            }
            if kind.is_dir() {
                if name == "node_modules" {
                    continue;
                }
                if depth < DEEP {
                    left.push_back((path.clone(), depth + 1));
                }
            }
            all.push(Entry {
                folded: fold(&name),
                path,
                folder: kind.is_dir(),
            });
        }
    }
    all
}

fn files_in(all: &[Entry], query: &str) -> Vec<Hit> {
    let name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    };
    best(all, query, SHOWN)
        .into_iter()
        .filter_map(|at| all.get(at))
        .filter_map(|entry| {
            Some(Hit {
                id: entry.path.to_string_lossy().into_owned(),
                name: name(&entry.path)?,
                place: entry.path.parent().and_then(name),
                kind: if entry.folder {
                    Kind::Folder
                } else {
                    Kind::File
                },
            })
        })
        .collect()
}

/// A page of Windows Settings: its address after `ms-settings:`, its name
/// there, and other words for it.
struct Page(&'static str, &'static str, &'static str);

const PAGES: [Page; 48] = [
    Page(
        "display",
        "Display",
        "screen resolution scale brightness hdr",
    ),
    Page("nightlight", "Night light", "blue warm screen"),
    Page("sound", "Sound", "volume speaker output input"),
    Page("apps-volume", "Volume mixer", "sound per app"),
    Page("notifications", "Notifications", "do not disturb alerts"),
    Page("quiethours", "Focus", "do not disturb"),
    Page("powersleep", "Power", "sleep battery screen off energy"),
    Page("batterysaver", "Battery", "saver energy power"),
    Page("storagesense", "Storage", "disk space clean up drive"),
    Page("multitasking", "Multitasking", "snap desktops alt tab"),
    Page("project", "Projecting to this PC", "wireless display cast"),
    Page("clipboard", "Clipboard", "copy history paste"),
    Page("remotedesktop", "Remote Desktop", "connect from another pc"),
    Page("about", "About", "pc name specs version processor memory"),
    Page("bluetooth", "Bluetooth and devices", "pair headphones"),
    Page("printers", "Printers and scanners", "print"),
    Page("mousetouchpad", "Mouse", "pointer speed scroll"),
    Page("devices-touchpad", "Touchpad", "gestures scroll"),
    Page("camera", "Camera", "webcam"),
    Page("usb", "USB", "devices"),
    Page(
        "network-status",
        "Network and internet",
        "connection online",
    ),
    Page("network-wifi", "Wi-Fi", "wireless internet network"),
    Page("network-ethernet", "Ethernet", "cable wired network"),
    Page("network-vpn", "VPN", "private network"),
    Page("network-mobilehotspot", "Mobile hotspot", "share internet"),
    Page("network-airplanemode", "Aeroplane mode", "airplane flight"),
    Page("network-proxy", "Proxy", "network"),
    Page(
        "personalization-background",
        "Background",
        "wallpaper desktop picture",
    ),
    Page(
        "colors",
        "Colours",
        "dark mode light mode theme accent colors",
    ),
    Page("themes", "Themes", "look wallpaper icons"),
    Page("lockscreen", "Lock screen", "picture"),
    Page("personalization-start", "Start", "menu"),
    Page("taskbar", "Taskbar", "tray icons"),
    Page("fonts", "Fonts", "typeface"),
    Page("appsfeatures", "Installed apps", "uninstall remove program"),
    Page("defaultapps", "Default apps", "open with browser"),
    Page("startupapps", "Startup apps", "start with windows"),
    Page(
        "signinoptions",
        "Sign-in options",
        "password pin hello fingerprint face",
    ),
    Page("dateandtime", "Date and time", "clock time zone"),
    Page("regionlanguage", "Language and region", "keyboard format"),
    Page("typing", "Typing", "autocorrect keyboard text"),
    Page("gaming-gamemode", "Game Mode", "games"),
    Page("gaming-gamebar", "Game Bar", "record games capture"),
    Page(
        "easeofaccess-display",
        "Text size",
        "bigger larger accessibility",
    ),
    Page(
        "easeofaccess-visualeffects",
        "Visual effects",
        "animation transparency",
    ),
    Page("privacy-microphone", "Microphone access", "privacy mic"),
    Page("privacy-webcam", "Camera access", "privacy webcam"),
    Page("windowsupdate", "Windows Update", "updates restart version"),
];

struct Words(String);

impl Named for Words {
    fn folded(&self) -> &str {
        &self.0
    }
}

/// The pages whose name fits, then those whose other words do.
fn pages(query: &str) -> Vec<Hit> {
    let folded = |text: fn(&Page) -> &'static str| -> Vec<Words> {
        PAGES.iter().map(|page| Words(fold(text(page)))).collect()
    };
    let mut found = best(&folded(|page| page.1), query, SHOWN);
    for at in best(&folded(|page| page.2), query, SHOWN) {
        if !found.contains(&at) {
            found.push(at);
        }
    }
    found
        .into_iter()
        .take(SHOWN)
        .filter_map(|at| PAGES.get(at))
        .map(|page| Hit {
            id: page.0.to_owned(),
            name: page.1.to_owned(),
            place: None,
            kind: Kind::Setting,
        })
        .collect()
}

/// The page's address, if it is one of the list.
fn page(id: &str) -> Option<String> {
    let known = PAGES.iter().any(|page| page.0 == id);
    known.then(|| format!("ms-settings:{id}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Google,
    Bing,
    DuckDuckGo,
}

/// The address that searches the web for `query`.
fn web(query: &str, engine: Engine) -> String {
    use std::fmt::Write;

    let mut url = String::from(match engine {
        Engine::Google => "https://www.google.com/search?q=",
        Engine::Bing => "https://www.bing.com/search?q=",
        Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
    });
    for byte in query.trim().bytes() {
        if byte.is_ascii_alphanumeric() {
            url.push(char::from(byte));
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

#[cfg(windows)]
pub use here::{files, open, open_web, quick};

#[cfg(windows)]
mod here {
    use std::path::{Component, Path, PathBuf};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::{Duration, Instant};

    use kaleo_core::search::{Named, best};
    use kaleo_core::win::apps::shell;
    use tracing::{info, warn};
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
        FOLDERID_Pictures, FOLDERID_Videos,
    };

    use super::{Engine, Entry, Hit, Kind, MOST, SHOWN, files_in, names, page, pages, web};
    use crate::local::com::Com;
    use crate::local::files::{is_program, known};
    use crate::local::launch::{self, App};

    /// How long the names stay after the last question, and how old they
    /// may get.
    const STAY: Duration = Duration::from_mins(2);
    const OLD: Duration = Duration::from_mins(1);

    struct Kept {
        names: Arc<Vec<Entry>>,
        read: Instant,
        asked: Instant,
    }

    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

    impl Named for App {
        fn folded(&self) -> &str {
            &self.folded
        }
    }

    fn roots() -> Vec<PathBuf> {
        [
            &FOLDERID_Desktop,
            &FOLDERID_Documents,
            &FOLDERID_Downloads,
            &FOLDERID_Pictures,
            &FOLDERID_Music,
            &FOLDERID_Videos,
        ]
        .into_iter()
        .filter_map(known)
        .collect()
    }

    /// Apps and settings: these are there at once.
    pub fn quick(query: &str) -> Vec<Hit> {
        let apps = launch::apps();
        let mut hits: Vec<Hit> = best(&apps.all, query, SHOWN)
            .into_iter()
            .filter_map(|at| apps.all.get(at))
            .map(|app| Hit {
                id: app.id.clone(),
                name: app.name.clone(),
                place: None,
                kind: Kind::App,
            })
            .collect();
        hits.extend(pages(query));
        hits
    }

    /// Files and folders: the first question of a search waits until their
    /// names are read.
    pub fn files(query: &str) -> Vec<Hit> {
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let names = match kept.as_mut() {
            Some(kept) if kept.read.elapsed() < OLD => {
                kept.asked = now;
                Arc::clone(&kept.names)
            }
            old => {
                let first = old.is_none();
                let names = Arc::new(names(&roots(), MOST));
                let ms = now.elapsed().as_millis();
                info!(names = names.len(), ms, "find: names read");
                *kept = Some(Kept {
                    names: Arc::clone(&names),
                    read: Instant::now(),
                    asked: Instant::now(),
                });
                if first {
                    std::thread::spawn(forget);
                }
                names
            }
        };
        drop(kept);
        files_in(&names, query)
    }

    /// Lets the names go once nobody searches any more.
    fn forget() {
        let mut wait = STAY;
        loop {
            std::thread::sleep(wait);
            let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
            let since = kept.as_ref().map_or(STAY, |kept| kept.asked.elapsed());
            if since >= STAY {
                *kept = None;
                return;
            }
            wait = STAY.saturating_sub(since);
        }
    }

    /// Opens what was found, now or by an earlier search.
    pub fn open(id: &str, kind: Kind) {
        info!(?kind, "find: opened");
        match kind {
            Kind::App => launch::open(id),
            Kind::Setting => {
                if let Some(page) = page(id) {
                    start(&page, None);
                }
            }
            Kind::File | Kind::Folder => {
                let path = PathBuf::from(id);
                let own = path
                    .components()
                    .all(|part| !matches!(part, Component::ParentDir | Component::CurDir))
                    && roots().iter().any(|root| path.starts_with(root));
                if !own {
                    return;
                }
                let download = known(&FOLDERID_Downloads).is_some_and(|dir| path.starts_with(dir));
                // One press must not run what was downloaded.
                if download && is_program(&path) {
                    let _com = Com::enter();
                    if let Err(err) = shell::show_in_folder(&path) {
                        warn!(%err, "find: its folder didn't open");
                    }
                } else {
                    start(&path.to_string_lossy(), path.parent());
                }
            }
        }
    }

    /// Opens the browser with the words.
    pub fn open_web(query: &str, engine: Engine) {
        if !query.trim().is_empty() {
            start(&web(query, engine), None);
        }
    }

    fn start(target: &str, directory: Option<&Path>) {
        let _com = Com::enter();
        if let Err(err) = shell::open(target, directory, false) {
            // What it was stays out of the log.
            warn!(code = err.code().0, "find: not opened");
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test may fail")]
mod tests {
    use super::*;

    #[test]
    fn files_are_found_by_name_and_hidden_ones_are_not() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Documents");
        for folder in ["Budget", ".git", "node_modules"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join("budget 2027.xlsx"), "x").unwrap();
        }
        std::fs::write(root.join("~$budget.xlsx"), "x").unwrap();
        let all = names(std::slice::from_ref(&root), 100);
        let hits = files_in(&all, "budg");
        let found: Vec<_> = hits
            .iter()
            .map(|hit| (hit.name.as_str(), hit.place.as_deref(), hit.kind))
            .collect();
        assert_eq!(
            found,
            [
                ("Budget", Some("Documents"), Kind::Folder),
                ("budget 2027.xlsx", Some("Budget"), Kind::File)
            ]
        );
        assert_eq!(names(&[root], 1).len(), 1);
    }

    #[test]
    fn settings_are_found_by_name_first_then_by_their_other_words() {
        let names =
            |query: &str| -> Vec<String> { pages(query).into_iter().map(|hit| hit.name).collect() };
        assert_eq!(names("night light"), ["Night light"]);
        assert_eq!(names("dark mode"), ["Colours"]);
        assert_eq!(names("sound").first().map(String::as_str), Some("Sound"));
        assert_eq!(page("colors").as_deref(), Some("ms-settings:colors"));
        assert_eq!(page("colors&x"), None);
        for one in &PAGES {
            assert_eq!(PAGES.iter().filter(|page| page.0 == one.0).count(), 1);
        }
    }

    #[test]
    fn words_for_the_web_are_written_safely() {
        assert_eq!(
            web(" café & co#1 ", Engine::Bing),
            "https://www.bing.com/search?q=caf%C3%A9%20%26%20co%231"
        );
    }
}
