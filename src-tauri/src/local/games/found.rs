//! The Windows side: where the stores are, which apps are open, and
//! starting a game.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::outside;
use kaleo_core::win::apps::{ClickInput, program_description, shell};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};

use super::{Game, Install, NOTE, Open, Session, Start, Store};
use super::{LOG, epic, queued, running, sorted, steam};
use crate::local::com::Com;
use crate::local::registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, children, number, text};
use crate::local::ring;

/// The library is read again after this long, when someone asks.
const LIBRARY: i64 = 60_000;
/// What is downloading: at every reading while something does, else less.
const QUEUE_BUSY: i64 = 1_500;
const QUEUE_IDLE: i64 = 10_000;
/// Larger than any store's picture.
const PICTURE: u64 = 1_500_000;
const ICON_PX: u32 = 96;

const STEAM: &str = r"Software\Valve\Steam";
const GOG: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";
/// The games Windows has seen running, for its own Game Bar.
const SEEN: &str = r"System\GameConfigStore\Children";

/// What the widgets are told.
#[derive(Debug, Default)]
pub struct View {
    pub games: Vec<Game>,
    pub sessions: Vec<Session>,
    /// The id of the one that runs.
    pub on: Option<String>,
}

static GAMES: Mutex<(i64, Vec<Game>)> = Mutex::new((0, Vec::new()));
static QUEUE: Mutex<(i64, Vec<Install>)> = Mutex::new((0, Vec::new()));
/// Known from the first widget that asks.
static APP: OnceLock<AppHandle> = OnceLock::new();
static THREAD: Mutex<Option<Sender<()>>> = Mutex::new(None);

fn steam_dir() -> Option<PathBuf> {
    text(HKEY_CURRENT_USER, STEAM, "SteamPath")
        .map(|path| PathBuf::from(path.replace('/', "\\")))
        .filter(|path| path.is_dir())
}

fn epic_dir() -> PathBuf {
    std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from)
        .join(r"Epic\EpicGamesLauncher\Data\Manifests")
}

fn gog() -> Vec<Game> {
    children(HKEY_LOCAL_MACHINE, GOG)
        .into_iter()
        .filter_map(|id| {
            let path = format!(r"{GOG}\{id}");
            let value = |name| text(HKEY_LOCAL_MACHINE, &path, name);
            // An add-on names the game it belongs to.
            if value("dependsOn").is_some() {
                return None;
            }
            let program = PathBuf::from(value("exe")?);
            program.is_file().then_some(())?;
            Some(Game {
                name: value("gameName")?,
                store: Store::Gog,
                dir: value("path").map(PathBuf::from),
                played: None,
                installing: false,
                picture: None,
                icon: Some(program.clone()),
                start: Start::Program(program),
                id: format!("gog:{id}"),
            })
        })
        .collect()
}

/// A Windows date: tenths of a microsecond since 1601.
fn since_1970(date: u64) -> Option<i64> {
    i64::try_from(date / 10_000)
        .ok()
        .map(|ms| ms - 11_644_473_600_000)
        .filter(|ms| *ms > 0)
}

/// The games Windows has seen that no store above has.
fn seen(known: &[Game]) -> Vec<Game> {
    let mut found: Vec<Game> = Vec::new();
    for id in children(HKEY_CURRENT_USER, SEEN) {
        let path = format!(r"{SEEN}\{id}");
        let Some(program) = text(HKEY_CURRENT_USER, &path, "MatchedExeFullPath") else {
            continue;
        };
        let place = program.to_lowercase();
        let in_known = known
            .iter()
            .filter_map(|game| game.dir.as_deref())
            .any(|dir| super::inside(&place, dir));
        let program = PathBuf::from(&program);
        if in_known || !program.is_file() {
            continue;
        }
        let xbox = xbox_folder(&program);
        let name = xbox
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| program_description(&program))
            .or_else(|| {
                program
                    .file_stem()
                    .map(|name| name.to_string_lossy().into_owned())
            });
        let Some(name) = name.map(outside::words) else {
            continue;
        };
        let played = number(HKEY_CURRENT_USER, &path, "LastAccessed").and_then(since_1970);
        let game = Game {
            id: format!("seen:{id}"),
            name,
            store: if xbox.is_some() {
                Store::Xbox
            } else {
                Store::Other
            },
            dir: xbox.or_else(|| program.parent().map(Path::to_path_buf)),
            played,
            installing: false,
            picture: None,
            icon: Some(program.clone()),
            start: Start::Program(program),
        };
        // Some games have more than one program.
        if let Some(twin) = found.iter_mut().find(|one| one.name == game.name) {
            if game.played > twin.played {
                *twin = game;
            }
        } else {
            found.push(game);
        }
    }
    found
}

/// `D:\XboxGames\Halo Infinite` for a program anywhere in it.
fn xbox_folder(program: &Path) -> Option<PathBuf> {
    let mut last = None;
    for folder in program.ancestors() {
        if folder
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("XboxGames"))
        {
            return last;
        }
        last = Some(folder.to_path_buf());
    }
    None
}

fn library() -> Vec<Game> {
    let mut games = GAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let now = ring::now();
    if (now - games.0).abs() >= LIBRARY {
        let mut found = steam_dir()
            .map(|dir| steam::games(&dir))
            .unwrap_or_default();
        found.extend(epic::games(&epic_dir()));
        found.extend(gog());
        let more = seen(&found);
        found.extend(more);
        if found.len() != games.1.len() {
            info!(games = found.len(), "games: library read");
        }
        *games = (now, found);
    }
    games.1.clone()
}

/// Whether the open app `key`, called `name`, is a game on this PC.
pub fn is_game(key: &str, name: &str) -> bool {
    let app = Open {
        key: key.to_owned(),
        name: name.to_owned(),
        active: true,
    };
    running(&library(), &[app], None).is_some()
}

/// Everything Game library and Session timer show.
pub fn read(app: AppHandle) -> View {
    let _ = APP.set(app);
    let games = library();
    let (last, sessions, on) = LOG
        .read(|log| (log.last.clone(), log.sessions.clone(), log.on.clone()))
        .unwrap_or_default();
    View {
        games: sorted(games, &last, ring::now()),
        sessions,
        on,
    }
}

pub fn installs() -> Vec<Install> {
    let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
    let now = ring::now();
    let busy = queue.1.iter().any(|one| one.runs);
    if (now - queue.0).abs() >= if busy { QUEUE_BUSY } else { QUEUE_IDLE } {
        let mut found = steam_dir()
            .map(|dir| {
                steam::installs(&dir, now, |id| {
                    number(
                        HKEY_CURRENT_USER,
                        &format!(r"{STEAM}\Apps\{id}"),
                        "Updating",
                    ) == Some(1)
                })
            })
            .unwrap_or_default();
        found.extend(epic::installs(&epic_dir()));
        *queue = (now, queued(found));
    }
    queue.1.clone()
}

/// The picture of game `id` as a `data:` URL, and whether it is only its
/// icon.
///
/// The id `steam` is Steam itself.
pub fn art(id: &str) -> Option<(String, bool)> {
    if id == "steam" {
        return icon(&text(HKEY_CURRENT_USER, STEAM, "SteamExe")?.replace('/', "\\"));
    }
    let game = library().into_iter().find(|game| game.id == id)?;
    let picture = game
        .picture
        .filter(|path| path.metadata().is_ok_and(|data| data.len() <= PICTURE))
        .and_then(|path| std::fs::read(path).ok());
    if let Some(picture) = picture {
        let text = crate::apps::base64(&picture);
        return Some((format!("data:image/jpeg;base64,{text}"), false));
    }
    icon(&game.icon?.to_string_lossy())
}

fn icon(program: &str) -> Option<(String, bool)> {
    let _com = Com::enter();
    let png = shell::icon_png(&[program.to_owned()], ICON_PX)?;
    let text = crate::apps::base64(&png);
    Some((format!("data:image/png;base64,{text}"), true))
}

/// Starts game `id`, as its own shortcut would, or brings it to the front
/// if it runs. Only a game found on this PC has an id.
pub fn start(id: &str) {
    let Some(game) = library().into_iter().find(|game| game.id == id) else {
        return;
    };
    let open = open_apps();
    if let Some(app) = open.iter().find(|app| super::is(&game, app)) {
        // A click on the app in front would minimize it.
        if !app.active {
            let click = ClickInput {
                seen_running: true,
                ..ClickInput::default()
            };
            crate::apps::press(app.key.clone(), click);
        }
        return;
    }
    info!(store = ?game.store, "games: start asked for");
    let _com = Com::enter();
    let started = match &game.start {
        Start::Link(link) => shell::open(link, None, false),
        Start::Program(program) => {
            // Some games only start through the Start menu's entry.
            let entry = shell::start_apps().into_iter().find(|app| {
                app.exe.as_deref() == Some(program.as_path())
                    || app.name.eq_ignore_ascii_case(&game.name)
            });
            match entry {
                Some(app) => shell::open(&format!(r"shell:AppsFolder\{}", app.app_id), None, false),
                None => shell::open(&program.to_string_lossy(), program.parent(), false),
            }
        }
    };
    if let Err(err) = started {
        warn!(%err, "games: not started");
    }
}

/// Opens a store's own app, on its downloads where it has a link for that.
pub fn open_store(store: Store, downloads: bool) {
    let link = match (store, downloads) {
        (Store::Steam, true) => "steam://open/downloads",
        (Store::Steam, false) => "steam://open/games",
        (Store::Epic, _) => "com.epicgames.launcher://apps",
        (Store::Gog, _) => "goggalaxy://",
        (Store::Xbox | Store::Other, _) => "xbox://",
    };
    if let Err(err) = shell::open(link, None, false) {
        warn!(%err, ?store, "games: the store didn't open");
    }
}

/// Whether a Game library or Session timer is on the desktop. Called for
/// every change of the widgets.
pub fn wanted(yes: bool) {
    let before = LOG.want(yes, || {});
    let mut thread = THREAD.lock().unwrap_or_else(PoisonError::into_inner);
    if !yes {
        // Its thread ends with the sender.
        *thread = None;
    } else if !before || thread.is_none() {
        let (sender, asked) = mpsc::channel();
        let _ = sender.send(());
        let started = std::thread::Builder::new()
            .name("games".into())
            .spawn(move || watch(&asked));
        match started {
            Ok(_) => *thread = Some(sender),
            Err(err) => warn!(%err, "games: no thread, no times"),
        }
    }
}

/// The dock's list of apps changed.
pub fn apps_changed() {
    let thread = THREAD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(thread) = thread.as_ref() {
        let _ = thread.send(());
    }
}

fn open_apps() -> Vec<Open> {
    crate::ipc::APPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|app| !app.windows.is_empty())
        .map(|app| Open {
            key: app.key.clone(),
            name: app.name.clone(),
            active: app.active,
        })
        .collect()
}

/// Sleeps until an app opens or closes, and once a minute while a game
/// runs.
fn watch(asked: &Receiver<()>) {
    let note = Duration::from_millis(NOTE.unsigned_abs());
    // When the running game's time was last noted; none without a game.
    let mut noted: Option<Instant> = None;
    let mut before = Vec::new();
    loop {
        let left = noted.map(|at| note.saturating_sub(at.elapsed()));
        let news = match left {
            Some(left) => asked.recv_timeout(left),
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if news == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        // A window's title may change many times a second.
        while asked.try_recv().is_ok() {}
        let open = open_apps();
        if open == before && noted.is_none_or(|at| at.elapsed() < note) && !before.is_empty() {
            continue;
        }
        let games = library();
        // A list that is held is there or given up in three seconds; this
        // thread can wait that long.
        LOG.unread();
        let mut other = false;
        LOG.note(|log| {
            let on = running(&games, &open, log.on.as_deref());
            let was = log.on.clone();
            let settled = log.settle(&games, ring::now());
            let changed = log.look(
                on.map(|game| (game.id.as_str(), game.name.as_str())),
                ring::now(),
            );
            other = was != log.on;
            noted = log.on.is_some().then(Instant::now);
            settled || changed
        });
        if other {
            debug!(playing = noted.is_some(), "games: another state");
            tell();
        }
        before = open;
    }
}

/// The widgets read again.
fn tell() {
    if let Some(app) = APP.get() {
        let _ = crate::ipc::GamesChanged.emit(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_xbox_game_is_known_by_its_folder() {
        let folder = |path: &str| xbox_folder(Path::new(path));
        assert_eq!(
            folder(r"D:\XboxGames\Halo Infinite\Content\Halo.exe"),
            Some(PathBuf::from(r"D:\XboxGames\Halo Infinite"))
        );
        assert_eq!(folder(r"C:\Riot Games\VALORANT\live\VALORANT.exe"), None);
    }

    #[test]
    fn windows_dates_are_read() {
        assert_eq!(since_1970(116_444_736_010_000_000), Some(1_000));
        assert_eq!(since_1970(0), None);
    }
}
