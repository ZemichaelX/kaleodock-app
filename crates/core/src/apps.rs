//! Apps in the dock: pinned apps and open windows, grouped by app.
//!
//! Pure logic, unit-tested on any OS. The Windows side (`win::apps`) finds
//! the windows and what app each belongs to; this module decides what the
//! dock shows, in what order, and what a click does.
//!
//! An app is known by its App User Model ID (AUMID) when it has one (Store
//! apps, and desktop apps that set one, such as browsers and editors), and
//! otherwise by its program's path, the way the Windows taskbar groups them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::outside;

/// What identifies an app. Comparisons ignore case, as Windows does for
/// both AUMIDs and paths.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Identity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aumid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<PathBuf>,
}

impl Identity {
    /// The key the dock groups by: the AUMID if there is one, else the path.
    #[must_use]
    pub fn key(&self) -> String {
        match (&self.aumid, &self.exe) {
            (Some(aumid), _) => format!("aumid:{}", aumid.to_lowercase()),
            (None, Some(exe)) => format!("path:{}", exe.to_string_lossy().to_lowercase()),
            (None, None) => String::from("unknown"),
        }
    }

    fn aumid_key(&self) -> Option<String> {
        self.aumid.as_deref().map(str::to_lowercase)
    }

    fn exe_key(&self) -> Option<String> {
        self.exe
            .as_deref()
            .map(|exe| exe.to_string_lossy().to_lowercase())
    }

    /// Whether a window with this identity belongs to `pin`. The AUMIDs
    /// decide when both have one. A program can set its AUMID for the whole
    /// process, where other programs can't read it, so a window without one
    /// still matches a pinned shortcut that has one by its program.
    #[must_use]
    pub fn belongs_to(&self, pin: &Self) -> bool {
        match (self.aumid_key(), pin.aumid_key()) {
            (Some(window), Some(pinned)) => window == pinned,
            _ => match (self.exe_key(), pin.exe_key()) {
                (Some(window), Some(pinned)) => same_program(&window, &pinned),
                _ => false,
            },
        }
    }
}

/// Which of `pins` an app's window belongs to: the first, as in the dock.
#[must_use]
pub fn pin_of(window: &Identity, pins: &[PinnedApp]) -> Option<usize> {
    pins.iter().position(|pin| window.belongs_to(&pin.identity))
}

/// Whether a window's program is the pinned one: the same file, or the
/// same file name one folder down from it. Apps that update themselves in
/// place (Figma, Discord, Slack) pin a launcher at `<app>\Figma.exe` that
/// starts the current version at `<app>\app-126.12.8\Figma.exe`. Both
/// paths come lowercased.
fn same_program(window: &str, pinned: &str) -> bool {
    if window == pinned {
        return true;
    }
    let (Some((window_dir, window_file)), Some((pinned_dir, pinned_file))) =
        (window.rsplit_once('\\'), pinned.rsplit_once('\\'))
    else {
        return false;
    };
    window_file == pinned_file
        && window_dir
            .strip_prefix(pinned_dir)
            .and_then(|rest| rest.strip_prefix('\\'))
            .is_some_and(|folder| !folder.is_empty() && !folder.contains('\\'))
}

/// The AUMID File Explorer's pin carries. Explorer's own windows don't
/// carry it, so they are given it (see [`known_aumid`]).
pub const EXPLORER_AUMID: &str = "Microsoft.Windows.Explorer";

/// The AUMID Windows groups a program's windows under when the windows
/// don't say: File Explorer's windows run in `<Windows>\explorer.exe`.
#[must_use]
pub fn known_aumid(exe: &Path, windows_dir: &Path) -> Option<&'static str> {
    let exe = exe.to_string_lossy().to_lowercase().replace('/', "\\");
    let explorer = format!(
        "{}\\explorer.exe",
        windows_dir
            .to_string_lossy()
            .to_lowercase()
            .replace('/', "\\")
            .trim_end_matches('\\')
    );
    (exe == explorer).then_some(EXPLORER_AUMID)
}

/// An app of the Start menu that is really a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Folder {
    /// For the log.
    pub name: &'static str,
    /// What `explorer.exe` takes for another window of it, if anything.
    pub with: Option<&'static str>,
}

/// The app `aumid` names, if it is really a folder: opened by its AUMID
/// again, it only shows the window it has (KD-408), so another window is
/// asked of `explorer.exe`. File Explorer takes nothing, so it opens where
/// the user has it open, as Win+E does. Every other app opens another window
/// itself when its AUMID is started again, or has only one (Settings).
/// Seen on Windows 11's Explorer (build 26100) for the first two; the third
/// is the same kind of folder.
#[must_use]
pub fn folder_app(aumid: &str) -> Option<Folder> {
    const FOLDERS: [(&str, Folder); 3] = [
        (
            EXPLORER_AUMID,
            Folder {
                name: "File Explorer",
                with: None,
            },
        ),
        (
            "Microsoft.Windows.ControlPanel",
            Folder {
                name: "Control Panel",
                with: Some("/n,shell:::{26EE0668-A00A-44D7-9371-BEB064C98683}"),
            },
        ),
        (
            "Microsoft.Windows.AdministrativeTools",
            Folder {
                name: "Windows Tools",
                with: Some("/n,shell:::{D20EA4E1-3957-11D2-A40B-0C5020524153}"),
            },
        ),
    ];
    FOLDERS
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(aumid))
        .map(|&(_, folder)| folder)
}

/// The folder ([`folder_app`]) that an app started this way is, for another
/// window of it. A pinned shortcut that opens something of its own keeps its
/// way, also where it carries File Explorer's AUMID: one to another program
/// or folder (Projects), or to `<Windows>\explorer.exe` with arguments
/// (`has_arguments`, asked only for that one). Without arguments that is
/// File Explorer itself, as is a shortcut that names no target.
#[must_use]
pub fn opens_folder(
    launch: Option<&Launch>,
    identity: &Identity,
    windows_dir: &Path,
    has_arguments: impl FnOnce(&Path) -> bool,
) -> Option<Folder> {
    let by_launch = match (launch, &identity.exe) {
        (Some(Launch::Shortcut { path }), Some(target))
            if known_aumid(target, windows_dir).is_none() || has_arguments(path) =>
        {
            return None;
        }
        (Some(Launch::AppsFolder { aumid }), _) => Some(aumid),
        _ => None,
    };
    folder_app(identity.aumid.as_ref().or(by_launch)?)
}

/// Whether the dock shows a window that has no title, as the taskbar does:
/// minimised, it couldn't be reached any other way. Not Windows' own: its
/// panes over the desktop have none, and a folder always has one. Nor the
/// empty frame of a Store app that is still starting (`has_app` says
/// whether an app is in it), which has its title once the app is there.
#[must_use]
pub fn shows_untitled(class: &str, exe: Option<&Path>, has_app: bool) -> bool {
    let program = exe
        .map(|exe| exe.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let program = program.rsplit(['\\', '/']).next().unwrap_or_default();
    has_app
        && !matches!(
            program,
            "explorer.exe"
                | "shellexperiencehost.exe"
                | "shellhost.exe"
                | "startmenuexperiencehost.exe"
                | "searchhost.exe"
                | "searchapp.exe"
                | "textinputhost.exe"
                | "lockapp.exe"
        )
        && class != "XamlExplorerHostIslandWindow"
}

/// How to start an app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Launch {
    /// A shortcut (`.lnk`): keeps the app's arguments and working folder.
    Shortcut { path: PathBuf },
    /// A Store app or any app Windows lists by AUMID
    /// (`shell:AppsFolder\<aumid>`).
    AppsFolder { aumid: String },
    /// A program, started without arguments.
    Exe { path: PathBuf },
}

/// A pinned app, as saved in the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PinnedApp {
    pub name: String,
    pub identity: Identity,
    pub launch: Launch,
}

impl PinnedApp {
    /// A pin for an app of the Start menu's. The ID Windows makes from a
    /// program's path is no AUMID: its windows are known by the program.
    #[must_use]
    pub fn listed(name: String, app_id: String, exe: Option<PathBuf>) -> Self {
        let own_id = exe.is_none() || !app_id.contains('\\');
        Self {
            name,
            identity: Identity {
                aumid: own_id.then(|| app_id.clone()),
                exe,
            },
            launch: Launch::AppsFolder { aumid: app_id },
        }
    }
}

/// The apps section of the settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppsSettings {
    /// In dock order.
    pub pinned: Vec<PinnedApp>,
    /// The Windows taskbar's pins were copied in once, on the first start.
    pub imported_taskbar_pins: bool,
}

/// An open window the taskbar would show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWindow {
    /// The window handle, as a number.
    pub id: u64,
    pub identity: Identity,
    pub title: String,
    /// The app's name, for apps that aren't pinned.
    pub app_name: String,
    /// How to start another copy, for apps that aren't pinned.
    pub launch: Option<Launch>,
    pub minimized: bool,
    /// The window flashed for attention and hasn't been looked at since.
    pub attention: bool,
}

/// One app in the dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockApp {
    pub key: String,
    pub name: String,
    pub identity: Identity,
    pub pinned: bool,
    /// Its windows, oldest first.
    pub windows: Vec<u64>,
    /// One of its windows is in the foreground.
    pub active: bool,
    pub attention: bool,
    pub launch: Option<Launch>,
}

/// Keeps the dock's order: every app in it, pinned or running, as the user
/// left it, the way the Windows taskbar does.
///
/// - Pinned apps keep the settings' order among themselves.
/// - A running app that isn't pinned goes at the end when it opens, keeps
///   whatever place it has (dragged between pins, too) while it runs, and
///   leaves when it closes.
/// - Pinning an app keeps it where it is; unpinning a running one too.
#[derive(Debug, Default)]
pub struct Arranger {
    order: Vec<String>,
}

impl Arranger {
    /// The dock's apps in dock order. `windows` comes oldest first.
    pub fn arrange(
        &mut self,
        pins: &[PinnedApp],
        windows: &[OpenWindow],
        foreground: Option<u64>,
    ) -> Vec<DockApp> {
        let mut apps = group(pins, windows, foreground);
        self.reconcile(&apps);
        apps.sort_by_key(|app| self.position(&app.key));
        apps
    }

    /// Brings the order up to date with the apps in the dock now: drops the
    /// ones that left, places new pins after the pin before them, puts the
    /// pins in the settings' order in the places pins hold, and adds new
    /// running apps at the end. `apps` holds the pins first, in settings
    /// order.
    fn reconcile(&mut self, apps: &[DockApp]) {
        self.order
            .retain(|key| apps.iter().any(|app| &app.key == key));
        let pinned: Vec<&str> = apps
            .iter()
            .filter(|app| app.pinned)
            .map(|app| app.key.as_str())
            .collect();
        for (index, key) in pinned.iter().enumerate() {
            if self.order.iter().any(|known| known == key) {
                continue;
            }
            let at = pinned[..index]
                .iter()
                .rev()
                .find_map(|before| self.order.iter().position(|known| known == before))
                .map_or(0, |found| found + 1);
            self.order.insert(at, (*key).to_owned());
        }
        let slots: Vec<usize> = self
            .order
            .iter()
            .enumerate()
            .filter(|(_, key)| pinned.contains(&key.as_str()))
            .map(|(slot, _)| slot)
            .collect();
        for (slot, key) in slots.into_iter().zip(&pinned) {
            if let Some(place) = self.order.get_mut(slot) {
                (*key).clone_into(place);
            }
        }
        for app in apps.iter().filter(|app| !app.pinned) {
            if !self.order.contains(&app.key) {
                self.order.push(app.key.clone());
            }
        }
    }

    fn position(&self, key: &str) -> usize {
        self.order
            .iter()
            .position(|known| known == key)
            .unwrap_or(usize::MAX)
    }

    /// Moves `key` to place `to` among the dock's apps (0 is the first after
    /// Start). Returns where it was and where it went, or None if the dock
    /// doesn't hold it.
    pub fn move_to(&mut self, key: &str, to: usize) -> Option<(usize, usize)> {
        let from = self.order.iter().position(|known| known == key)?;
        let moved = self.order.remove(from);
        let to = to.min(self.order.len());
        self.order.insert(to, moved);
        Some((from, to))
    }

    /// Every app in the dock by key, in its order.
    #[must_use]
    pub fn order(&self) -> &[String] {
        &self.order
    }

    /// Takes the dock back to an order it had (Undo in Edit dock). Apps
    /// that came since go to the end, as a new one does.
    pub fn restore(&mut self, order: Vec<String>) {
        self.order = order;
    }

    /// `key` goes to place `to`, whether the dock holds it yet or not; with
    /// none said, behind the last of `pins`.
    pub fn put(&mut self, key: &str, to: Option<usize>, pins: &[PinnedApp]) {
        self.order.retain(|known| known != key);
        let behind = || {
            let last = pins
                .iter()
                .filter_map(|pin| {
                    let pin = pin.identity.key();
                    self.order.iter().position(|known| *known == pin)
                })
                .max();
            last.map_or(0, |last| last + 1)
        };
        let to = to.unwrap_or_else(behind).min(self.order.len());
        self.order.insert(to, key.to_owned());
    }

    /// Puts `pins` in dock order, so a pin dragged or newly pinned is saved
    /// where it shows. Pins the dock doesn't hold yet keep their order, at
    /// the end. Returns whether anything moved.
    pub fn order_pins(&self, pins: &mut [PinnedApp]) -> bool {
        let before: Vec<String> = pins.iter().map(|pin| pin.identity.key()).collect();
        pins.sort_by_key(|pin| self.position(&pin.identity.key()));
        pins.iter().map(|pin| pin.identity.key()).ne(before)
    }
}

/// The dock's apps, pinned ones first in settings order, then the other
/// running apps in the order their windows came.
fn group(pins: &[PinnedApp], windows: &[OpenWindow], foreground: Option<u64>) -> Vec<DockApp> {
    let mut apps: Vec<DockApp> = pins
        .iter()
        .map(|pin| DockApp {
            key: pin.identity.key(),
            name: pin.name.clone(),
            identity: pin.identity.clone(),
            pinned: true,
            windows: Vec::new(),
            active: false,
            attention: false,
            launch: Some(pin.launch.clone()),
        })
        .collect();
    let pinned = apps.len();
    for window in windows {
        // The pins came first, one each.
        let index = pin_of(&window.identity, pins).or_else(|| {
            let key = window.identity.key();
            apps[pinned..]
                .iter()
                .position(|app| app.key == key)
                .map(|found| found + pinned)
        });
        let index = index.unwrap_or_else(|| {
            apps.push(DockApp {
                key: window.identity.key(),
                name: window.app_name.clone(),
                identity: window.identity.clone(),
                pinned: false,
                windows: Vec::new(),
                active: false,
                attention: false,
                launch: window.launch.clone(),
            });
            apps.len() - 1
        });
        if let Some(app) = apps.get_mut(index) {
            app.windows.push(window.id);
            app.active |= foreground == Some(window.id);
            app.attention |= window.attention;
        }
    }
    apps
}

/// App icons are 28 DIP on the M dock and grow with the dock size and with
/// hover magnification (1.35). Icons are made at that largest size, in
/// physical pixels, rounded up to a multiple of 8, so they never scale up.
#[must_use]
pub fn icon_px(dock_height_dip: f64, scale: f64) -> u32 {
    const ICON_M: f64 = 28.0;
    const DOCK_M: f64 = 62.0;
    const MAGNIFY: f64 = 1.35;
    let px = (ICON_M * dock_height_dip / DOCK_M * MAGNIFY * scale.max(1.0)).ceil();
    let px = if px.is_finite() {
        px.clamp(16.0, 256.0)
    } else {
        64.0
    };
    // Within 16..=256 after the clamp.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px = px as u32;
    px.div_ceil(8) * 8
}

/// Start can close as the dock's button is pressed (it closes when it
/// loses the keyboard), so by the time the click arrives it can already be
/// gone. A close this recent was that click's doing.
pub const START_CLOSED_BY_CLICK: std::time::Duration = std::time::Duration::from_millis(500);

/// Whether a click on the Start button should press the Windows key: yes
/// to open Start, and yes to close it while it is still open, but not when
/// Start closed `closed_ago` because of this very click (pressing then
/// would open it again).
#[must_use]
pub fn start_needs_press(open_now: bool, closed_ago: Option<std::time::Duration>) -> bool {
    open_now || closed_ago.is_none_or(|ago| ago >= START_CLOSED_BY_CLICK)
}

/// The longest an app started from the dock shows as starting while no
/// new window of its has appeared.
pub const START_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// An app started from the dock: when, and how many windows it had then.
/// It shows as starting, and plain clicks don't start it again, until a
/// new window of its appears or [`START_WAIT`] passes. Some apps (Slack,
/// Teams) show nothing for seconds, and each click would start another
/// copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Starting {
    pub since: std::time::Instant,
    pub windows: usize,
}

impl Starting {
    /// Still starting at `now`, with `windows` open.
    #[must_use]
    pub fn pending(self, now: std::time::Instant, windows: usize) -> bool {
        windows <= self.windows && now.saturating_duration_since(self.since) < START_WAIT
    }

    /// How long until it stops counting as starting, at the latest.
    #[must_use]
    pub fn left(self, now: std::time::Instant) -> std::time::Duration {
        START_WAIT.saturating_sub(now.saturating_duration_since(self.since))
    }
}

/// Tells an app that starts from one that was only without a window for a
/// while: Snipping Tool puts its own away to capture the screen, others stay
/// in the tray. The Island said "Launched" for each of them (KD-695).
#[derive(Debug, Default)]
pub struct Comebacks {
    /// The processes each app's windows were of since it last started.
    had: HashMap<String, HashSet<u32>>,
    open: HashSet<String>,
    back: HashSet<String>,
    /// When each app that has no window any more lost its last.
    gone: HashMap<String, Instant>,
}

/// A window this soon after the app's last one is the same app going on, also
/// from another process: after a capture Snipping Tool opens a new one within
/// a few seconds.
const SOON_BACK: Duration = Duration::from_secs(20);

/// An app with a window open, as [`Comebacks::look`] sees it.
#[derive(Debug, Clone)]
pub struct Opened<'a> {
    pub key: &'a str,
    /// The processes its windows are of. Empty where that says nothing, as
    /// one of Windows' own holds the windows of many.
    pub pids: Vec<u32>,
    /// It was started from the dock just now.
    pub asked: bool,
}

impl Comebacks {
    /// The apps with a window open now.
    pub fn look(&mut self, apps: &[Opened<'_>], now: Instant) {
        let (gone, open) = (&mut self.gone, &mut self.open);
        gone.retain(|_, at| now.saturating_duration_since(*at) < SOON_BACK);
        open.retain(|key| {
            let still = apps.iter().any(|app| app.key == key);
            if !still {
                gone.insert(key.clone(), now);
            }
            still
        });
        self.back.retain(|key| self.open.contains(key));
        for app in apps {
            let had = self.had.entry(app.key.to_owned()).or_default();
            if self.open.insert(app.key.to_owned()) {
                let same = self.gone.remove(app.key).is_some()
                    || app.pids.iter().all(|pid| had.contains(pid));
                if same && !app.pids.is_empty() && !app.asked {
                    self.back.insert(app.key.to_owned());
                } else {
                    had.clear();
                }
            }
            had.extend(&app.pids);
        }
    }

    /// The app's windows came back; it didn't start.
    #[must_use]
    pub fn is_back(&self, key: &str) -> bool {
        self.back.contains(key)
    }
}

/// The first name worth showing: trimmed, not empty. For an app's name,
/// tried in Windows' order.
#[must_use]
pub fn first_name<'a>(candidates: impl IntoIterator<Item = Option<&'a str>>) -> Option<String> {
    candidates
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|name| !name.is_empty())
        .map(|name| outside::words(name.to_owned()))
}

/// Where a program's description may be in its version block, in order:
/// each (language, code page) pair the program lists, then US English in
/// Unicode and in Windows-1252, which most programs without a list use.
#[must_use]
pub fn description_keys(translations: &[u16]) -> Vec<String> {
    let mut pairs: Vec<(u16, u16)> = translations
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    for fallback in [(0x0409, 0x04B0), (0x0409, 0x04E4)] {
        if !pairs.contains(&fallback) {
            pairs.push(fallback);
        }
    }
    pairs
        .into_iter()
        .map(|(language, code_page)| {
            format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened<'a>(key: &'a str, pids: &[u32], asked: bool) -> Opened<'a> {
        Opened {
            key,
            pids: pids.to_vec(),
            asked,
        }
    }

    #[test]
    fn a_window_of_the_same_process_came_back_and_a_new_one_started() {
        let mut seen = Comebacks::default();
        let at = Instant::now();
        let later = at + SOON_BACK;
        seen.look(&[opened("snip", &[7], false)], at);
        assert!(!seen.is_back("snip"), "its first window");
        seen.look(&[], at);
        seen.look(&[opened("snip", &[7], false)], later);
        assert!(seen.is_back("snip"), "away for a capture, however long");
        // For as long as it is open, with a second window too.
        seen.look(&[opened("snip", &[7, 8], false)], later);
        assert!(seen.is_back("snip"));
        seen.look(&[], later);
        assert!(!seen.is_back("snip"));
        let soon = later + SOON_BACK / 2;
        seen.look(&[opened("snip", &[9], false)], soon);
        assert!(seen.is_back("snip"), "from another process, but at once");
        seen.look(&[], soon);
        seen.look(&[opened("snip", &[11], false)], soon + SOON_BACK);
        assert!(!seen.is_back("snip"), "ended and started again");
    }

    #[test]
    fn asked_for_from_the_dock_or_of_a_shared_process_it_started() {
        let mut seen = Comebacks::default();
        let now = Instant::now();
        for asked in [false, true] {
            seen.look(
                &[opened("chat", &[7], asked), opened("files", &[], false)],
                now,
            );
            assert!(!seen.is_back("chat"));
            assert!(!seen.is_back("files"));
            seen.look(&[], now);
        }
    }

    fn exe(path: &str) -> Identity {
        Identity {
            aumid: None,
            exe: Some(PathBuf::from(path)),
        }
    }

    fn aumid(id: &str, path: &str) -> Identity {
        Identity {
            aumid: Some(id.into()),
            exe: Some(PathBuf::from(path)),
        }
    }

    /// KD-171: minimised, such a window couldn't be reached.
    #[test]
    fn an_app_put_in_goes_behind_the_last_pinned_one_or_where_it_was_let_go() {
        let exe_pin = |name: &str| pin(name, exe(&format!(r"C:\{name}.exe")));
        let x = window(1, exe(r"C:\x.exe"));
        let mut pins = vec![exe_pin("a"), exe_pin("b")];
        let mut arranger = Arranger::default();
        // x runs and isn't pinned; the user has it first.
        arranger.arrange(&pins, std::slice::from_ref(&x), None);
        arranger.move_to(r"path:c:\x.exe", 0);
        let before = arranger.order().to_vec();

        // Out of the panel: behind b, though it runs in front of a.
        arranger.put(r"path:c:\x.exe", None, &pins);
        pins.push(exe_pin("x"));
        arranger.order_pins(&mut pins);
        let shown = arranger.arrange(&pins, std::slice::from_ref(&x), None);
        assert_eq!(short(&shown), ["a", "b", "x"]);

        // Let go between a and b.
        arranger.put(r"path:c:\n.exe", Some(1), &pins);
        pins.push(exe_pin("n"));
        assert!(arranger.order_pins(&mut pins));
        let shown = arranger.arrange(&pins, std::slice::from_ref(&x), None);
        assert_eq!(short(&shown), ["a", "n", "b", "x"]);

        // Undo, twice at once: as it was at the start.
        pins.retain(|pin| pin.name == "a" || pin.name == "b");
        arranger.restore(before);
        let shown = arranger.arrange(&pins, &[x], None);
        assert_eq!(short(&shown), ["x", "a", "b"]);
    }

    #[test]
    fn a_window_without_a_title_is_shown_unless_windows_own() {
        let shows = |class: &str, exe: &str| shows_untitled(class, Some(Path::new(exe)), true);
        assert!(shows("SDL_app", r"C:\Games\Tiny\tiny.exe"));
        assert!(shows("Notepad", r"C:\Tools\my explorer.exe"));
        // A program whose path Windows won't say.
        assert!(shows_untitled("Main", None, true));
        assert!(!shows("CabinetWClass", r"C:\Windows\explorer.exe"));
        assert!(!shows(
            "Xaml",
            r"C:\Windows\SystemApps\x\ShellExperienceHost.exe"
        ));
        assert!(!shows_untitled(
            "ApplicationFrameWindow",
            Some(Path::new(r"C:\Windows\System32\ApplicationFrameHost.exe")),
            false
        ));
    }

    #[test]
    fn a_start_menu_app_is_known_by_its_id_or_else_its_program() {
        let path = r"C:\Program Files (x86)\Steam\steam.exe";
        let exe_only = exe(path);
        let made = r"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\Steam\steam.exe";
        let steam = PinnedApp::listed("Steam".into(), made.into(), Some(path.into()));
        assert_eq!(steam.identity, exe_only);
        assert_eq!(steam.launch, Launch::AppsFolder { aumid: made.into() });
        let own = "com.squirrel.Discord.Discord";
        let discord = PinnedApp::listed("Discord".into(), own.into(), Some(path.into()));
        assert_eq!(discord.identity.aumid.as_deref(), Some(own));
        // Nothing else to know it by.
        let store = PinnedApp::listed("Odd".into(), made.into(), None);
        assert_eq!(store.identity.aumid.as_deref(), Some(made));
    }

    fn pin(name: &str, identity: Identity) -> PinnedApp {
        PinnedApp {
            name: name.into(),
            launch: Launch::Exe {
                path: identity.exe.clone().unwrap_or_default(),
            },
            identity,
        }
    }

    fn window(id: u64, identity: Identity) -> OpenWindow {
        OpenWindow {
            id,
            app_name: identity.key(),
            identity,
            title: format!("window {id}"),
            launch: None,
            minimized: false,
            attention: false,
        }
    }

    fn keys(apps: &[DockApp]) -> Vec<String> {
        apps.iter().map(|app| app.name.clone()).collect()
    }

    #[test]
    fn pinned_apps_come_first_then_running_ones_in_the_order_they_opened() {
        let pins = [
            pin(
                "Files",
                aumid("Microsoft.Windows.Explorer", r"C:\Windows\explorer.exe"),
            ),
            pin("Notepad", exe(r"C:\Windows\notepad.exe")),
        ];
        let windows = [
            window(10, exe(r"C:\Tools\b.exe")),
            window(11, exe(r"C:\Windows\NOTEPAD.EXE")),
            window(12, exe(r"C:\Tools\a.exe")),
        ];
        let apps = Arranger::default().arrange(&pins, &windows, Some(11));
        assert_eq!(
            keys(&apps),
            [
                "Files",
                "Notepad",
                r"path:c:\tools\b.exe",
                r"path:c:\tools\a.exe"
            ]
        );
        let notepad = &apps[1];
        assert_eq!(notepad.windows, [11]);
        assert!(notepad.active && notepad.pinned);
        assert!(apps[0].windows.is_empty() && !apps[0].active);
    }

    #[test]
    fn windows_of_one_app_are_grouped() {
        let windows = [
            window(1, exe(r"C:\a.exe")),
            window(2, exe(r"C:\b.exe")),
            window(3, exe(r"C:\A.exe")),
        ];
        let apps = Arranger::default().arrange(&[], &windows, None);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].windows, [1, 3]);
    }

    #[test]
    fn a_running_app_keeps_its_place_while_others_come_and_go() {
        let mut arranger = Arranger::default();
        let a = window(1, exe(r"C:\a.exe"));
        let b = window(2, exe(r"C:\b.exe"));
        let c = window(3, exe(r"C:\c.exe"));
        arranger.arrange(&[], &[a.clone(), b.clone()], None);
        // a's window closes and reopens with a new handle: it goes last.
        let reopened = window(4, exe(r"C:\a.exe"));
        let apps = arranger.arrange(&[], &[b.clone(), c.clone()], None);
        assert_eq!(keys(&apps), [r"path:c:\b.exe", r"path:c:\c.exe"]);
        // The window list comes in any order; the dock order stays.
        let apps = arranger.arrange(&[], &[c, reopened, b], None);
        assert_eq!(
            keys(&apps),
            [r"path:c:\b.exe", r"path:c:\c.exe", r"path:c:\a.exe"]
        );
    }

    fn short(apps: &[DockApp]) -> Vec<String> {
        keys(apps)
            .iter()
            .map(|key| {
                key.trim_start_matches(r"path:c:\")
                    .trim_end_matches(".exe")
                    .to_lowercase()
            })
            .collect()
    }

    #[test]
    fn dragging_a_pin_saves_the_new_order() {
        let mut arranger = Arranger::default();
        let mut pins = vec![
            pin("A", exe(r"C:\a.exe")),
            pin("B", exe(r"C:\b.exe")),
            pin("C", exe(r"C:\c.exe")),
        ];
        arranger.arrange(&pins, &[], None);
        assert_eq!(arranger.move_to(r"path:c:\c.exe", 0), Some((2, 0)));
        assert!(arranger.order_pins(&mut pins));
        let apps = arranger.arrange(&pins, &[], None);
        assert_eq!(short(&apps), ["c", "a", "b"]);
        // Saving and reading back the same order changes nothing.
        assert!(!arranger.order_pins(&mut pins));
        // A drop past the end lands last; an unknown app moves nothing.
        assert_eq!(arranger.move_to(r"path:c:\c.exe", 9), Some((0, 2)));
        assert_eq!(arranger.move_to("path:c:\\gone.exe", 0), None);
    }

    #[test]
    fn a_running_app_dragged_between_pins_stays_there_until_it_closes() {
        let mut arranger = Arranger::default();
        let mut pins = vec![pin("A", exe(r"C:\a.exe")), pin("B", exe(r"C:\b.exe"))];
        let x = window(7, exe(r"C:\x.exe"));
        assert_eq!(
            short(&arranger.arrange(&pins, std::slice::from_ref(&x), None)),
            ["a", "b", "x"]
        );
        arranger.move_to(r"path:c:\x.exe", 1);
        // Pins never move for it, and it stays as other windows come.
        assert!(!arranger.order_pins(&mut pins));
        let y = window(8, exe(r"C:\y.exe"));
        let apps = arranger.arrange(&pins, &[x.clone(), y.clone()], None);
        assert_eq!(short(&apps), ["a", "x", "b", "y"]);
        // Closed, it leaves; opened again, it goes last.
        assert_eq!(
            short(&arranger.arrange(&pins, std::slice::from_ref(&y), None)),
            ["a", "b", "y"]
        );
        let apps = arranger.arrange(&pins, &[y, window(9, exe(r"C:\x.exe"))], None);
        assert_eq!(short(&apps), ["a", "b", "y", "x"]);
    }

    #[test]
    fn pinning_keeps_an_app_in_place_and_settings_edits_apply() {
        let mut arranger = Arranger::default();
        let mut pins = vec![pin("A", exe(r"C:\a.exe")), pin("B", exe(r"C:\b.exe"))];
        let x = window(7, exe(r"C:\x.exe"));
        arranger.arrange(&pins, std::slice::from_ref(&x), None);
        arranger.move_to(r"path:c:\x.exe", 1);
        // Pinned: the service adds it last, then puts the pins in dock order.
        pins.push(pin("X", exe(r"C:\x.exe")));
        assert!(arranger.order_pins(&mut pins));
        let apps = arranger.arrange(&pins, std::slice::from_ref(&x), None);
        assert_eq!(short(&apps), ["a", "x", "b"]);
        assert!(apps.iter().all(|app| app.pinned));
        // Unpinned while running: it stays where it is.
        pins.retain(|pin| pin.name != "X");
        assert_eq!(
            short(&arranger.arrange(&pins, std::slice::from_ref(&x), None)),
            ["a", "x", "b"]
        );
        // The settings file says B before A: pins swap, x keeps its place.
        let edited = vec![pins[1].clone(), pins[0].clone()];
        assert_eq!(
            short(&arranger.arrange(&edited, &[x], None)),
            ["b", "x", "a"]
        );
        // A pin added in the file goes after the pin before it there.
        let added = vec![
            edited[0].clone(),
            pin("N", exe(r"C:\n.exe")),
            edited[1].clone(),
        ];
        assert_eq!(short(&arranger.arrange(&added, &[], None)), ["b", "n", "a"]);
    }

    #[test]
    fn aumids_decide_when_both_sides_have_one() {
        // Two Chrome profiles: same program, different AUMIDs.
        let work = aumid("Chrome.Work", r"C:\Chrome\chrome.exe");
        let home = aumid("Chrome.Home", r"C:\Chrome\chrome.exe");
        assert!(!work.belongs_to(&home));
        assert!(work.belongs_to(&aumid("chrome.work", r"D:\elsewhere.exe")));
        // A process-wide AUMID can't be read, so the path decides.
        let code = aumid("Microsoft.VisualStudioCode", r"C:\Code\Code.exe");
        assert!(exe(r"c:\code\code.exe").belongs_to(&code));
        // Nothing to compare: never a match.
        assert!(!Identity::default().belongs_to(&Identity::default()));
    }

    #[test]
    fn a_window_of_a_self_updating_app_belongs_to_its_launcher_pin() {
        let figma = aumid(
            "com.squirrel.figma.Figma",
            r"C:\Users\A\AppData\Local\Figma\Figma.exe",
        );
        let running = exe(r"C:\Users\A\AppData\Local\Figma\app-126.12.8\figma.exe");
        assert!(running.belongs_to(&figma));
        let apps = Arranger::default().arrange(
            &[pin("Figma", figma.clone())],
            &[window(4, running)],
            None,
        );
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].windows, [4]);
        // Another program in that folder, or two folders down, is not it.
        assert!(!exe(r"C:\Users\A\AppData\Local\Figma\app-1\Update.exe").belongs_to(&figma));
        assert!(!exe(r"C:\Users\A\AppData\Local\Figma\a\b\Figma.exe").belongs_to(&figma));
        // A program next to the launcher's folder, not in it.
        assert!(!exe(r"C:\Users\A\AppData\Local\FigmaX\Figma.exe").belongs_to(&figma));
    }

    #[test]
    fn only_folders_need_explorer_for_another_window() {
        // As Win+E: where the user has File Explorer open.
        let explorer = folder_app(EXPLORER_AUMID);
        assert_eq!(explorer.map(|folder| folder.with), Some(None));
        assert_eq!(folder_app("microsoft.windows.explorer"), explorer);
        for (id, name, place) in [
            (
                "ControlPanel",
                "Control Panel",
                "26EE0668-A00A-44D7-9371-BEB064C98683",
            ),
            (
                "AdministrativeTools",
                "Windows Tools",
                "D20EA4E1-3957-11D2-A40B-0C5020524153",
            ),
        ] {
            let with = format!("/n,shell:::{{{place}}}");
            let folder = folder_app(&format!("Microsoft.Windows.{id}"));
            assert_eq!(folder.map(|folder| folder.name), Some(name));
            assert_eq!(folder.and_then(|folder| folder.with), Some(with.as_str()));
        }
        // Tried on Windows too: these open another window by their id
        // (Settings has only one). This PC wasn't in that PC's list.
        for app in [
            "Microsoft.Windows.Computer",
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\notepad.exe",
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\mspaint.exe",
            r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\win32calc.exe",
            "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            "MSEdge",
            "",
        ] {
            assert_eq!(folder_app(app), None, "{app}");
        }
    }

    #[test]
    fn a_pinned_folder_of_the_users_own_keeps_its_way() {
        let shortcut = Launch::Shortcut {
            path: r"C:\Pins\Any.lnk".into(),
        };
        let own = |aumid: Option<&str>, target: Option<&str>| Identity {
            aumid: aumid.map(str::to_owned),
            exe: target.map(PathBuf::from),
        };
        let folder = |launch: &Launch, identity: &Identity, arguments: bool| {
            let launch = Some(launch);
            let windows = Path::new(r"C:\WINDOWS");
            opens_folder(launch, identity, windows, |_| arguments).map(|folder| folder.name)
        };
        // Windows' own pin, the same from the Start menu's list, and its
        // windows with nothing pinned.
        let explorer = Some(EXPLORER_AUMID);
        let listed = Launch::AppsFolder {
            aumid: EXPLORER_AUMID.into(),
        };
        let program = Launch::Exe {
            path: r"C:\Windows\explorer.exe".into(),
        };
        let windows = own(explorer, Some(r"C:\Windows\explorer.exe"));
        for (launch, identity) in [
            // Whatever its shortcut names on this version of Windows.
            (&shortcut, &own(explorer, None)),
            (&shortcut, &windows),
            (&listed, &own(explorer, None)),
            (&listed, &own(None, None)),
            (&listed, &windows),
            (&program, &windows),
        ] {
            assert_eq!(folder(launch, identity, false), Some("File Explorer"));
        }
        // To another folder or program, and to Explorer with a folder.
        for aumid in [explorer, None] {
            for target in [r"D:\Projects", r"C:\Tools\explorer.exe"] {
                let to = own(aumid, Some(target));
                assert_eq!(folder(&shortcut, &to, false), None, "{target}");
            }
            let to = own(aumid, Some(r"C:\Windows\explorer.exe"));
            assert_eq!(folder(&shortcut, &to, true), None);
        }
    }

    #[test]
    fn explorer_windows_join_the_file_explorer_pin() {
        let windows_dir = Path::new(r"C:\WINDOWS");
        let found = known_aumid(Path::new(r"C:\Windows\explorer.exe"), windows_dir);
        assert_eq!(found, Some(EXPLORER_AUMID));
        assert_eq!(
            known_aumid(Path::new(r"C:\Tools\explorer.exe"), windows_dir),
            None
        );
        // Explorer's pin is a shortcut to a folder: an AUMID and no program.
        let pinned = Identity {
            aumid: Some(EXPLORER_AUMID.into()),
            exe: None,
        };
        let running = aumid(EXPLORER_AUMID, r"C:\Windows\explorer.exe");
        assert!(running.belongs_to(&pinned));
    }

    #[test]
    fn attention_shows_on_the_app() {
        let mut flashing = window(1, exe(r"C:\a.exe"));
        flashing.attention = true;
        let apps = Arranger::default().arrange(&[], &[flashing, window(2, exe(r"C:\a.exe"))], None);
        assert!(apps[0].attention);
    }

    #[test]
    fn a_started_app_shows_as_starting_until_a_new_window_or_ten_seconds() {
        let since = std::time::Instant::now();
        let second = std::time::Duration::from_secs(1);
        let cold = Starting { since, windows: 0 };
        assert!(cold.pending(since, 0));
        assert!(cold.pending(since + 9 * second, 0));
        // Its first window ends it.
        assert!(!cold.pending(since + second, 1));
        // So do ten seconds with nothing.
        assert!(!cold.pending(since + 10 * second, 0));
        assert_eq!(cold.left(since + 4 * second), 6 * second);
        assert_eq!(cold.left(since + 11 * second), std::time::Duration::ZERO);
        // A new copy of an app that is open (Shift+click): a new window ends it.
        let more = Starting { since, windows: 2 };
        assert!(more.pending(since + second, 2));
        assert!(!more.pending(since + second, 3));
    }

    #[test]
    fn the_start_button_toggles_start() {
        use std::time::Duration;
        // Closed for a while, or never seen: open it.
        assert!(start_needs_press(false, None));
        assert!(start_needs_press(false, Some(Duration::from_secs(4))));
        // Still open when the click arrives: close it.
        assert!(start_needs_press(true, None));
        // Closed a moment ago by this click: leave it closed.
        assert!(!start_needs_press(false, Some(Duration::from_millis(120))));
    }

    #[test]
    fn icons_are_made_at_the_largest_size_they_are_shown() {
        // M at 100%: 28 x 1.35 = 37.8, rounded up to 40.
        assert_eq!(icon_px(62.0, 1.0), 40);
        // L at 200%: 34.3 x 1.35 x 2 = 92.6, rounded up to 96.
        assert_eq!(icon_px(76.0, 2.0), 96);
        assert_eq!(icon_px(48.0, 1.25), 40);
        // An unknown scale counts as 100%.
        assert_eq!(icon_px(62.0, f64::NAN), 40);
    }

    #[test]
    fn pinned_apps_round_trip_through_json() -> Result<(), serde_json::Error> {
        let settings = AppsSettings {
            pinned: vec![PinnedApp {
                name: "Terminal".into(),
                identity: aumid("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", r"C:\wt.exe"),
                launch: Launch::AppsFolder {
                    aumid: "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into(),
                },
            }],
            imported_taskbar_pins: true,
        };
        let json = serde_json::to_string(&settings)?;
        assert!(json.contains(r#""kind":"appsFolder""#));
        assert_eq!(serde_json::from_str::<AppsSettings>(&json)?, settings);
        Ok(())
    }

    #[test]
    fn an_app_takes_the_first_name_windows_has() {
        assert_eq!(
            first_name([None, Some("  "), Some(" Psiphon 3 "), Some("psiphon3")]),
            Some("Psiphon 3".to_owned())
        );
        assert_eq!(
            first_name([Some("App"), Some("Other")]),
            Some("App".to_owned())
        );
        assert_eq!(first_name([None, Some("")]), None);
    }

    #[test]
    fn a_description_is_looked_up_in_the_programs_languages_then_us_english() {
        assert_eq!(
            description_keys(&[0x0407, 0x04B0]),
            [
                "\\StringFileInfo\\040704b0\\FileDescription",
                "\\StringFileInfo\\040904b0\\FileDescription",
                "\\StringFileInfo\\040904e4\\FileDescription",
            ]
        );
        // Listed already: not tried twice. A stray odd word is ignored.
        assert_eq!(description_keys(&[0x0409, 0x04E4, 7]).len(), 2);
    }
}
