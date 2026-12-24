//! What Search finds: apps, the user's own files by their name, and pages
//! of Windows Settings.
//!
//! The names of the files are read when someone starts to search and let go
//! two minutes after the last question. Nothing is written down and nothing
//! goes online; "Search the web" opens the browser with the words, at a
//! press.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use kaleo_core::search::{Named, best, fold, rank};

/// The most names kept: some 10 MB of them.
const MOST: usize = 150_000;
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

/// What a search of the files came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub hits: Vec<Hit>,
    /// Whether every file was read, so none is missing.
    pub all: bool,
}

struct Entry {
    /// Where its name ends in `Names::text`; the folded one follows, up to
    /// the next entry's start.
    start: u32,
    named: u32,
    /// The folder it is in, in `Names::folders`.
    parent: u32,
    folder: bool,
}

/// The names of the user's files, in one piece of memory: that goes back to
/// Windows as a whole, where a piece for each name would leave holes.
struct Names {
    text: String,
    entries: Vec<Entry>,
    folders: Vec<PathBuf>,
    all: bool,
}

struct Folded<'a>(&'a str, &'a Entry);

impl Named for Folded<'_> {
    fn folded(&self) -> &str {
        self.0
    }
}

impl Names {
    /// The files under `roots`: those of the first group to the end, then
    /// the next group's, and in each the nearest first. So a big photo
    /// folder never hides a document (KD-261). Folders that hide
    /// themselves, and those a tool fills, are left out.
    fn read(roots: &[&[PathBuf]], most: usize) -> Self {
        let mut names = Self {
            text: String::new(),
            entries: Vec::new(),
            folders: Vec::new(),
            all: true,
        };
        for group in roots {
            let mut left: VecDeque<PathBuf> = group.iter().cloned().collect();
            while let Some(dir) = left.pop_front() {
                if !names.read_folder(dir, roots, most, &mut left) {
                    names.all = false;
                    return names;
                }
            }
        }
        names
    }

    /// Reads one folder and puts those in it on the list. False when there
    /// is no room for all of it.
    fn read_folder(
        &mut self,
        dir: PathBuf,
        roots: &[&[PathBuf]],
        most: usize,
        left: &mut VecDeque<PathBuf>,
    ) -> bool {
        let (Ok(files), Ok(parent)) = (std::fs::read_dir(&dir), u32::try_from(self.folders.len()))
        else {
            return true;
        };
        self.folders.push(dir);
        for file in files.flatten() {
            let name = file.file_name();
            let name = name.to_string_lossy();
            // Of the link itself: what it points to may be anywhere.
            let Ok(kind) = file.file_type() else { continue };
            if name.starts_with(['.', '~', '$']) || name == "desktop.ini" || kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                let path = file.path();
                if name == "node_modules" || roots.iter().any(|group| group.contains(&path)) {
                    continue;
                }
                left.push_back(path);
            }
            let Ok(start) = u32::try_from(self.text.len()) else {
                return false;
            };
            if self.entries.len() >= most {
                return false;
            }
            self.text.push_str(&name);
            self.entries.push(Entry {
                start,
                named: u32::try_from(self.text.len()).unwrap_or(start),
                parent,
                folder: kind.is_dir(),
            });
            self.text.push_str(&fold(&name));
        }
        true
    }

    fn part(&self, from: u32, to: Option<u32>) -> &str {
        let at = |at: u32| usize::try_from(at).unwrap_or(usize::MAX);
        self.text
            .get(at(from)..to.map_or(self.text.len(), at))
            .unwrap_or_default()
    }

    /// Those that fit `query`, best first.
    fn find(&self, query: &str) -> Vec<Hit> {
        let asked = fold(query);
        let ends = self.entries.iter().skip(1).map(|next| Some(next.start));
        let fitting: Vec<Folded> = self
            .entries
            .iter()
            .zip(ends.chain([None]))
            .map(|(entry, end)| Folded(self.part(entry.named, end), entry))
            .filter(|name| rank(name.0, &asked).is_some())
            .collect();
        best(&fitting, query, SHOWN)
            .into_iter()
            .filter_map(|at| fitting.get(at))
            .filter_map(|&Folded(_, entry)| {
                let name = self.part(entry.start, Some(entry.named));
                let folder = self.folders.get(usize::try_from(entry.parent).ok()?)?;
                Some(Hit {
                    id: folder.join(name).to_string_lossy().into_owned(),
                    name: name.to_owned(),
                    place: Path::new(folder)
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned()),
                    kind: if entry.folder {
                        Kind::Folder
                    } else {
                        Kind::File
                    },
                })
            })
            .collect()
    }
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
    use windows::Win32::UI::Shell::FOLDERID_Downloads;

    use super::{Answer, Engine, Hit, Kind, MOST, Names, SHOWN, page, pages, web};
    use crate::local::com::Com;
    use crate::local::files::{is_program, known, media_folders, own_folders, written_folders};
    use crate::local::launch::{self, App};

    /// How long the names stay after the last question, and how old they
    /// may get.
    const STAY: Duration = Duration::from_mins(2);
    const OLD: Duration = Duration::from_mins(1);

    struct Kept {
        names: Arc<Names>,
        read: Instant,
        asked: Instant,
    }

    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

    impl Named for App {
        fn folded(&self) -> &str {
            &self.folded
        }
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
    pub fn files(query: &str) -> Answer {
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let names = match kept.as_mut() {
            Some(kept) if kept.read.elapsed() < OLD => {
                kept.asked = now;
                Arc::clone(&kept.names)
            }
            old => {
                let first = old.is_none();
                // The old names go first, so there are never two lists.
                *kept = None;
                let names = Arc::new(Names::read(&[&written_folders(), &media_folders()], MOST));
                let ms = now.elapsed().as_millis();
                info!(
                    names = names.entries.len(),
                    all = names.all,
                    ms,
                    "find: names read"
                );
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
        Answer {
            hits: names.find(query),
            all: names.all,
        }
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
                    && own_folders().iter().any(|root| path.starts_with(root));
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
        let hits = Names::read(&[std::slice::from_ref(&root)], 100).find("budg");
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
    }

    fn found(names: &Names, query: &str) -> Vec<String> {
        names.find(query).into_iter().map(|hit| hit.name).collect()
    }

    /// KD-261: 45,000 photos hid a file three folders down in Documents.
    #[test]
    fn a_big_photo_folder_never_hides_a_document() {
        let dir = tempfile::tempdir().unwrap();
        let [documents, pictures] = ["Documents", "Pictures"].map(|name| dir.path().join(name));
        let deep = documents.join("Work/2026/a/b/c/d/e/f/g/h");
        let photos = pictures.join("Camera Roll");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(&photos).unwrap();
        std::fs::write(deep.join("Budget final.xlsx"), "x").unwrap();
        for photo in 0..40 {
            std::fs::write(photos.join(format!("IMG_{photo}.jpg")), "x").unwrap();
        }
        let groups: [&[PathBuf]; 2] = [&[documents], &[pictures]];
        let some = Names::read(&groups, 30);
        assert_eq!(found(&some, "budget"), ["Budget final.xlsx"]);
        assert_eq!((some.entries.len(), some.all), (30, false));
        let hit = some.find("budget").remove(0);
        assert_eq!(Path::new(&hit.id), deep.join("Budget final.xlsx"));
        assert_eq!(hit.place.as_deref(), Some("h"));

        // 11 of Documents, the folder of photos and the photos: just room.
        let every = Names::read(&groups, 52);
        assert_eq!((every.entries.len(), every.all), (52, true));
        assert_eq!(found(&every, "img_39"), ["IMG_39.jpg"]);
        assert!(!Names::read(&groups, 51).all);
    }

    #[test]
    fn a_folder_inside_another_is_read_once_in_its_own_turn() {
        let dir = tempfile::tempdir().unwrap();
        let documents = dir.path().join("Documents");
        let pictures = documents.join("Pictures");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::write(documents.join("café.txt"), "x").unwrap();
        std::fs::write(pictures.join("cafe.jpg"), "x").unwrap();
        let names = Names::read(&[&[documents], &[pictures]], 100);
        assert_eq!(found(&names, "CAFE"), ["cafe.jpg", "café.txt"]);
        assert_eq!(names.entries.len(), 2);
    }

    /// The memory only this process holds, in KB.
    fn private() -> u64 {
        #[cfg(windows)]
        let bytes = kaleo_core::win::processes::Programs::default()
            .look(true)
            .into_iter()
            .find(|process| process.pid == std::process::id())
            .and_then(|process| process.bytes);
        #[cfg(not(windows))]
        let bytes = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|all| {
                let line = all.lines().find(|line| line.starts_with("RssAnon"))?;
                line.split_whitespace().nth(1)?.parse::<u64>().ok()
            })
            .map(|kb| kb * 1024);
        bytes.unwrap_or(0) / 1024
    }

    /// How long a full list takes and what it holds, on this PC. In the log
    /// also when it passes: that is what the limit rests on.
    #[test]
    fn a_full_list_is_read_and_let_go() {
        use std::io::Write;

        const FOLDERS: usize = 300;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Pictures");
        std::thread::scope(|scope| {
            for part in 0..8 {
                let root = &root;
                scope.spawn(move || {
                    for folder in (part..FOLDERS).step_by(8) {
                        let folder = root.join(format!("Holiday {folder}"));
                        std::fs::create_dir_all(&folder).unwrap();
                        for photo in 0..MOST / FOLDERS {
                            std::fs::File::create(folder.join(format!("IMG_2026_{photo:05}.jpg")))
                                .unwrap();
                        }
                    }
                });
            }
        });
        let roots: [&[PathBuf]; 1] = [std::slice::from_ref(&root)];
        let mut said = Vec::new();
        for _ in 0..3 {
            let before = private();
            let start = std::time::Instant::now();
            let names = Names::read(&roots, MOST);
            let read = start.elapsed().as_millis();
            assert_eq!((names.entries.len(), names.all), (MOST, false));
            let start = std::time::Instant::now();
            assert_eq!(names.find("img 2026 00499").len(), SHOWN);
            let find = start.elapsed().as_millis();
            let with = private();
            drop(names);
            let after = private();
            said.push(format!(
                "read in {read} ms, answered in {find} ms, private memory {before}, {with} and {after} KB"
            ));
        }
        // Not `println`, which a test that passes keeps to itself.
        writeln!(std::io::stderr(), "find: {MOST} names, {}", said.join("; ")).unwrap();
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
