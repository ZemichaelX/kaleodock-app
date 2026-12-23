//! Runs the wallpapers: a thread that sleeps until the folder's next
//! picture is due (none until a folder is used), and one per run of
//! downloads. Neither asks Windows anything while it waits.

use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use kaleo_core::online::windows::WindowsNet;
use kaleo_core::wallpapers::desk::{Contents, Desk, Job};
use kaleo_core::wallpapers::folder;
use kaleo_core::wallpapers::library::{File, Library, Shape, Wallpaper};
use kaleo_core::wallpapers::picks::Coming;
use kaleo_core::wallpapers::{Pick, Scene, Shown, WallpaperSettings};
use tauri::{AppHandle, Manager as _};
use tauri_specta::Event as _;
use tracing::{debug, info, warn};

use super::{
    FolderState, LibraryWallpaper, ScenePick, WallpaperChange, WallpaperFolder, WallpaperSet,
    WallpaperState, WallpapersChanged, WallpapersView,
};
use crate::apps::base64;
use crate::local::com::Com;
use crate::local::{cover, files};

/// The folder of the installer's wallpapers, and of the downloads.
const DIR: &str = "wallpapers";
/// The shorter side of the folder's small picture: 100 px at 200%.
const SMALL: u32 = 200;

struct Run {
    desk: Desk,
    downloading: bool,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static RUN: Mutex<Option<Run>> = Mutex::new(None);
/// Wakes the folder's thread, once it runs.
static LOOK: Mutex<Option<Sender<()>>> = Mutex::new(None);

fn run() -> MutexGuard<'static, Option<Run>> {
    RUN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Which shape of a wallpaper fits the main screen.
fn shape() -> Shape {
    kaleo_core::win::monitor::primary_monitor().map_or_else(Shape::default, |(rect, _)| {
        Shape::of(rect.width().unsigned_abs(), rect.height().unsigned_abs())
    })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| u64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

/// The wallpapers as they were saved.
pub fn configure(settings: WallpaperSettings) {
    let library = match Library::shipped() {
        Ok(library) => library,
        Err(err) => {
            warn!(%err, "wallpapers: no library");
            return;
        }
    };
    let Some(installed) = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(DIR)))
    else {
        warn!("wallpapers: the app's own folder is not known");
        return;
    };
    let mut desk = Desk::open(
        library,
        settings,
        installed,
        taskbar_guard::paths::data_dir().join(DIR),
    );
    desk.shape = shape();
    *run() = Some(Run {
        desk,
        downloading: false,
    });
}

/// Starts with the app: the folder turns on, if a Scene shows it.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let turns = run()
        .as_ref()
        .is_some_and(|run| run.desk.left_ms(now_ms()).is_some());
    if turns {
        look();
    }
}

/// The PC is awake again: a picture may have been due while it slept.
pub fn woke() {
    if let Some(wake) = LOOK.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        let _ = wake.send(());
    }
}

/// Has the folder read now, and again whenever its next picture is due.
fn look() {
    let mut look = LOOK.lock().unwrap_or_else(PoisonError::into_inner);
    if look.as_ref().is_some_and(|wake| wake.send(()).is_ok()) {
        return;
    }
    let (wake, woken) = mpsc::channel();
    let started = std::thread::Builder::new()
        .name("wallpaper-folder".into())
        .spawn(move || {
            loop {
                read_folder();
                let left = run().as_ref().and_then(|run| run.desk.left_ms(now_ms()));
                let ended = match left {
                    Some(ms) => {
                        woken.recv_timeout(Duration::from_millis(ms))
                            == Err(RecvTimeoutError::Disconnected)
                    }
                    None => woken.recv().is_err(),
                };
                if ended {
                    return;
                }
                // Several asked at once: one look answers them all.
                while woken.try_recv().is_ok() {}
            }
        });
    match started {
        Ok(_) => *look = Some(wake),
        Err(err) => warn!(%err, "wallpapers: the folder can't be followed"),
    }
}

/// Reads the folder without holding anything up: a drive that sleeps or a
/// share that is away can take a while to answer.
fn read_folder() {
    let Some(path) = run()
        .as_ref()
        .and_then(|run| run.desk.settings().folder.clone())
    else {
        return;
    };
    let found = folder::pictures(Path::new(&path));
    if let Err(err) = &found {
        // Never its path: that is the user's.
        debug!(kind = ?err.kind(), "wallpapers: the folder can't be read");
    }
    if let Some(run) = run().as_mut() {
        run.desk.read(&path, found, now_ms());
    }
    tell();
}

pub fn read() -> Option<WallpapersView> {
    let (seen, used) = {
        let guard = run();
        let desk = &guard.as_ref()?.desk;
        (view(desk), desk.settings().folder.is_some())
    };
    if used {
        look();
    }
    Some(seen)
}

/// Tells the page, if it is open.
fn tell() {
    let Some(app) = APP.get() else {
        return;
    };
    if app
        .get_webview_window(crate::settings_window::LABEL)
        .is_none()
    {
        return;
    }
    let Some(view) = run().as_ref().map(|run| view(&run.desk)) else {
        return;
    };
    if let Err(err) = WallpapersChanged(view).emit_to(app, crate::settings_window::LABEL) {
        warn!(%err, "wallpapers: the page wasn't told");
    }
}

/// Changes the desk, saves its settings if they are others now, and tells
/// the page.
fn with(change: impl FnOnce(&mut Desk)) {
    let saved = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        let before = run.desk.settings().clone();
        change(&mut run.desk);
        let now = run.desk.settings();
        (*now != before).then(|| now.clone())
    };
    if let Some(now) = saved {
        crate::settings_write::change("wallpapers", move |settings| settings.wallpapers = now);
    }
    tell();
}

pub fn change(change: WallpaperChange) {
    match change {
        WallpaperChange::Pick { scene, id } => {
            let shape = shape();
            with(|desk| {
                desk.shape = shape;
                desk.pick(scene.into(), Pick::Library(id));
            });
            download();
        }
        WallpaperChange::Folder(scene) => {
            with(|desk| desk.pick(scene.into(), Pick::Folder));
            look();
        }
        WallpaperChange::Every(every) => {
            with(|desk| desk.set_every(every.into(), now_ms()));
            look();
        }
        WallpaperChange::Shuffle(on) => with(|desk| desk.picks.settings.shuffle = on),
    }
}

pub fn choose_folder(scene: Scene) {
    let _com = Com::enter();
    match files::pick_folder("Choose a folder of wallpapers", "Choose") {
        Ok(Some(path)) => {
            if let Ok(path) = path.into_os_string().into_string() {
                with(|desk| desk.choose_folder(scene, path));
                look();
            }
        }
        Ok(None) => {}
        // Cancel is an error to Windows.
        Err(err) => debug!(%err, "wallpapers: no folder chosen"),
    }
}

/// Downloads what was picked and isn't here, one at a time, on a thread
/// that ends with the last.
fn download() {
    {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        if run.downloading {
            return;
        }
        run.downloading = true;
    }
    let started = std::thread::Builder::new()
        .name("wallpaper-download".into())
        .spawn(|| {
            while let Some(job) = next_job() {
                fetch(&job);
            }
        });
    if let Err(err) = started {
        warn!(%err, "wallpapers: no download");
        if let Some(run) = run().as_mut() {
            run.downloading = false;
        }
    }
}

/// The next one; none ends the thread, and the next pick starts another.
fn next_job() -> Option<Job> {
    let mut guard = run();
    let run = guard.as_mut()?;
    let job = run.desk.next_job();
    run.downloading = job.is_some();
    job
}

fn fetch(job: &Job) {
    let id = &job.id;
    info!(id, bytes = job.file.bytes, "wallpapers: downloading");
    let mut told = 0;
    let how = job.run(&mut WindowsNet, &mut |bytes| {
        if let Some(run) = run().as_mut() {
            run.desk.picks.progress(id, bytes);
        }
        let now = percent(bytes, &job.file);
        if now != told {
            told = now;
            tell();
        }
    });
    if let Err(why) = &how {
        warn!(id, %why, "wallpapers: not downloaded");
    }
    with(|desk| desk.ended(id, how));
}

fn percent(bytes: u64, file: &File) -> u8 {
    u8::try_from(bytes.saturating_mul(100) / file.bytes.max(1)).map_or(100, |share| share.min(100))
}

fn listed(desk: &Desk, one: &Wallpaper) -> LibraryWallpaper {
    let file = one.file(desk.shape);
    LibraryWallpaper {
        id: one.id.clone(),
        name: one.name.clone(),
        bytes: u32::try_from(file.bytes).unwrap_or(u32::MAX),
        state: match desk.picks.coming(&one.id) {
            Some(Coming::Bytes(bytes)) => WallpaperState::Coming(percent(bytes, file)),
            Some(Coming::Failed(why)) => WallpaperState::Failed(why.into()),
            None if desk.file(one).is_some() => WallpaperState::OnPc,
            None => WallpaperState::Away,
        },
    }
}

fn view(desk: &Desk) -> WallpapersView {
    let settings = desk.settings();
    let count = |number: usize| u32::try_from(number).unwrap_or(u32::MAX);
    WallpapersView {
        library: desk
            .library
            .sets()
            .iter()
            .map(|set| WallpaperSet {
                id: set.id.clone(),
                name: set.name.clone(),
                wallpapers: set
                    .ids
                    .iter()
                    .filter_map(|id| Some(listed(desk, desk.library.find(id)?)))
                    .collect(),
            })
            .collect(),
        scenes: Scene::ALL
            .into_iter()
            .map(|scene| ScenePick {
                scene: scene.into(),
                id: match settings.shown(&desk.library, scene) {
                    Some(Shown::Library(one)) => Some(one.id.clone()),
                    _ => None,
                },
                folder: matches!(settings.shown(&desk.library, scene), Some(Shown::Folder(_))),
                own: desk.library.own(scene).map(|own| own.id.clone()),
                waits_for: desk.picks.waits_for(scene).map(str::to_owned),
            })
            .collect(),
        folder: settings.folder.clone().map(|path| WallpaperFolder {
            path,
            state: match desk.contents() {
                Contents::Unread => FolderState::Reading,
                Contents::Gone => FolderState::Gone,
                Contents::Pictures(found) => FolderState::Pictures {
                    count: count(found.names.len()),
                    online: count(found.online),
                },
            },
            picture: desk
                .folder_picture()
                .and_then(|path| Some(path.file_name()?.to_str()?.to_owned())),
        }),
        every: settings.every.into(),
        shuffle: settings.shuffle,
    }
}

pub fn picture(id: Option<&str>) -> Option<String> {
    let path = {
        let guard = run();
        let desk = &guard.as_ref()?.desk;
        match id {
            Some(id) => desk.small(id),
            None => desk.folder_picture(),
        }?
    };
    if id.is_some() {
        let jpeg = std::fs::read(path)
            .inspect_err(|err| warn!(%err, id, "wallpapers: no small picture"))
            .ok()?;
        return Some(format!("data:image/jpeg;base64,{}", base64(&jpeg)));
    }
    let _com = Com::enter();
    cover::of_file(&path, SMALL).map(|(url, _, _)| url)
}
