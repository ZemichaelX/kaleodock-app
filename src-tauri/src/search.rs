//! Start search (Figma 689:64611; `docs/dock-behaviour.md`, "Start
//! search"): the panel the dock's Search button opens. It finds the apps
//! the Start menu lists and the apps the dock shows, windows by their
//! title, and calculations. Nothing goes online and nothing is kept on
//! disk.
//!
//! The Start menu's list (`shell:AppsFolder`) is read on a thread of its
//! own, never the UI's: the first time search opens, and again on each
//! open while a read takes under 50 ms (else when the last read is more
//! than 10 minutes old). Until the first read is done only the dock's apps
//! are found. Each read is logged (`search: index apps=N ms=M`). The list
//! stays in memory between opens; icons are loaded only for the rows on
//! screen and let go when search closes. While search is closed nothing
//! here runs: no thread, no timer. The one exception comes once, a few
//! seconds after the start ([`read_ahead`]): the list is read, and Windows
//! is asked for the icons Edit dock shows first, quietly (KD-515).
//!
//! Window titles are matched but never logged.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::appbar::to_px;
use kaleo_core::apps::PinnedApp;
use kaleo_core::calc::{self, Marks};
use kaleo_core::edit::Listed;
use kaleo_core::search::{Named, ask_ahead, best, fold, in_parts, program_name, rank};
use kaleo_core::taskband::is_packaged_aumid;
use kaleo_core::win::apps::{ClickInput, PutIn, shell};
use kaleo_core::win::monitor::primary_monitor;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{
    GetCurrentThread, GetThreadTimes, SetThreadPriority, THREAD_PRIORITY_LOWEST,
};

use crate::ipc::{
    APPS, AppIcon, DockAppInfo, ICONS, SearchApp, SearchCalc, SearchChoice, SearchIconsAdded,
    SearchIndexChanged, SearchResults, SearchWindowHit,
};

/// Apps a query shows at most: the best match and seven more fill the
/// results' column (Figma 689:65104).
const MAX_APPS: usize = 8;
/// Windows found by their title, at most.
const MAX_WINDOWS: usize = 5;
/// Pinned apps with an empty query: two rows of six (Figma 689:64972).
const MAX_PINNED: usize = 12;
/// A read of the Start menu's list this quick is done again on each open.
const QUICK_READ: Duration = Duration::from_millis(50);
/// A slower one is done again only when the last is this old.
const STALE_AFTER: Duration = Duration::from_mins(10);
/// Icons are loaded at the size the details show them (Figma 689:65104).
const ICON_DIP: f64 = 48.0;
/// How long icons that are read wait for the next ones: where Windows takes
/// long for each, they come as they are ready (KD-515).
const ICONS_EVERY: Duration = Duration::from_millis(60);
/// The start is over by then, also a PC's first one.
const AHEAD_AFTER: Duration = Duration::from_secs(6);
/// Edit dock shows 28 apps at first and asks for some rows more.
const AHEAD: usize = 60;
const DOCK_ID: &str = "dock:";
const START_ID: &str = "start:";

/// One app of the Start menu's list.
struct Entry {
    name: String,
    folded: String,
    app_id: String,
    exe: Option<PathBuf>,
}

/// The Start menu's list as last read.
struct Index {
    apps: Vec<Entry>,
    /// The entry for a dock key (`aumid:` or `path:`), where it is sure.
    by_dock: HashMap<String, usize>,
    read_in: Duration,
    read_at: Instant,
}

/// A thing a query can find: an app of the dock or of the Start menu.
struct Candidate {
    id: String,
    name: String,
    folded: String,
    program: Option<String>,
    icon: String,
    pinned: bool,
    windows: Vec<crate::ipc::DockWindowInfo>,
    packaged: bool,
    exe: Option<PathBuf>,
}

impl Named for Candidate {
    fn folded(&self) -> &str {
        &self.folded
    }

    fn program(&self) -> Option<&str> {
        self.program.as_deref()
    }
}

/// Work for the search thread.
enum Job {
    Read,
    Icons(Vec<String>, u32),
    Start {
        app_id: String,
        exe: Option<PathBuf>,
        elevated: bool,
    },
    Locate(PathBuf),
}

/// What is kept while search is open.
struct Open {
    jobs: Sender<Job>,
    room: f64,
    scale: f64,
    marks: Marks,
    /// Icons loaded since it opened, by key.
    icons: HashMap<String, String>,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static INDEX: Mutex<Option<Arc<Index>>> = Mutex::new(None);
static OPEN: Mutex<Option<Open>> = Mutex::new(None);
/// A read of the list is under way.
static READING: Mutex<bool> = Mutex::new(false);

/// From now on search can tell the UI what it found.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let spawned = std::thread::Builder::new()
        .name("search-ahead".into())
        .spawn(|| {
            std::thread::sleep(AHEAD_AFTER);
            read_ahead();
        });
    if let Err(err) = spawned {
        debug!(%err, "search: nothing is read ahead");
    }
}

/// On a PC where no program has asked for them Windows makes each icon when
/// it is first asked for, and Edit dock's first opening showed letters for
/// seconds (KD-515). So it is asked for them before, below everything else
/// on the PC. Windows keeps them; here only the list stays, as after any
/// opening. A panel that is open asks for its own.
fn read_ahead() {
    // SAFETY: this thread's first COM call; undone below before it ends.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let started = Instant::now();
    if begins_reading() {
        read();
    }
    // Only now: a panel that opens meanwhile waits for the list.
    // SAFETY: a pseudo-handle for the calling thread; nothing to free.
    let this = unsafe { GetCurrentThread() };
    // SAFETY: changes only the calling thread's own priority.
    let _ = unsafe { SetThreadPriority(this, THREAD_PRIORITY_LOWEST) };
    let index = INDEX.lock().ok().and_then(|index| index.clone());
    let drawn: HashSet<String> = ICONS
        .lock()
        .map(|icons| icons.iter().map(|icon| icon.key.clone()).collect())
        .unwrap_or_default();
    if let Some(index) = index {
        let of_dock: HashSet<usize> = drawn
            .iter()
            .filter_map(|key| index.by_dock.get(key).copied())
            .collect();
        let mut apps: Vec<_> = index.apps.iter().enumerate().collect();
        apps.retain(|(at, _)| !of_dock.contains(at));
        apps.sort_by(|(_, a), (_, b)| a.folded.cmp(&b.folded));
        let scale = primary_monitor().map_or(1.0, |(_, scale)| scale);
        let px = icon_px(scale);
        let asked = ask_ahead(apps.into_iter().take(AHEAD), |(_, app)| {
            if OPEN.lock().is_ok_and(|open| open.is_some()) {
                return None;
            }
            let asked = Instant::now();
            let _ = shell::icon_png(&[format!("shell:AppsFolder\\{}", app.app_id)], px);
            Some(asked.elapsed())
        });
        let ms = started.elapsed().as_millis();
        let cpu_ms = cpu_of_this_thread().map(|cpu| cpu.as_millis());
        info!(
            asked,
            ms, cpu_ms, "search: Windows has the first icons ready"
        );
    }
    if com {
        // SAFETY: matches the CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
}

/// The processor time this thread has had: what [`read_ahead`] costs.
fn cpu_of_this_thread() -> Option<Duration> {
    let [mut made, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: a pseudo-handle for the calling thread; nothing to free.
    let this = unsafe { GetCurrentThread() };
    // SAFETY: four valid places to write to, and a handle that may be asked.
    unsafe {
        GetThreadTimes(
            this,
            &raw mut made,
            &raw mut ended,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .ok()?;
    let hundreds_of_ns =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Some(Duration::from_nanos(
        (hundreds_of_ns(kernel) + hundreds_of_ns(user)) * 100,
    ))
}

fn icon_px(scale: f64) -> u32 {
    u32::try_from(to_px(ICON_DIP, scale)).unwrap_or(48)
}

/// Whether the list is this thread's to read: nobody has or is about to.
fn begins_reading() -> bool {
    if INDEX.lock().is_ok_and(|index| index.is_some()) {
        return false;
    }
    READING
        .lock()
        .is_ok_and(|mut reading| !std::mem::replace(&mut *reading, true))
}

/// Search is opening, `room` DIP tall at most: its thread starts, and the
/// Start menu's list is read again if it is quick to read or old.
pub fn opened(room: f64) {
    let scale = crate::dock::geometry().map_or(1.0, |dock| dock.scale);
    let marks = kaleo_core::win::clock::number_marks();
    let Ok(mut open) = OPEN.lock() else {
        return;
    };
    if open.is_none() {
        let (jobs, received) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("search".into())
            .spawn(move || work(&received));
        if let Err(err) = spawned {
            warn!(%err, "search: no thread; only the dock's apps are found");
        }
        *open = Some(Open {
            jobs,
            room,
            scale,
            marks,
            icons: HashMap::new(),
        });
    } else if let Some(open) = open.as_mut() {
        open.room = room;
        open.scale = scale;
        open.marks = marks;
    }
    let read = INDEX.lock().ok().is_none_or(|index| {
        index
            .as_ref()
            .is_none_or(|index| index.read_in < QUICK_READ || index.read_at.elapsed() > STALE_AFTER)
    });
    let reading = READING.lock().is_ok_and(|mut reading| {
        let already = *reading;
        *reading = read || already;
        already
    });
    if read
        && !reading
        && open
            .as_ref()
            .is_none_or(|open| open.jobs.send(Job::Read).is_err())
        && let Ok(mut reading) = READING.lock()
    {
        // No thread to read it: the next open tries again.
        *reading = false;
    }
}

/// Search is off the screen: its thread ends once its work is done, and
/// its icons are let go. The list stays for the next open.
pub fn closed() {
    if let Ok(mut open) = OPEN.lock()
        && let Some(open) = open.take()
    {
        debug!(icons = open.icons.len(), "search: closed");
    }
}

/// The thread's loop: until search closes and nothing is left to do.
fn work(jobs: &Receiver<Job>) {
    // SAFETY: this thread's first COM call; undone below before it ends.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    while let Ok(job) = jobs.recv() {
        run(job);
    }
    if com {
        // SAFETY: matches the CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
}

fn run(job: Job) {
    match job {
        Job::Read => read(),
        Job::Icons(keys, px) => load_icons(keys, px),
        Job::Start {
            app_id,
            exe,
            elevated,
        } => {
            let target = match (&exe, elevated) {
                (Some(exe), true) => exe.to_string_lossy().into_owned(),
                _ => format!("shell:AppsFolder\\{app_id}"),
            };
            let folder = exe
                .as_deref()
                .filter(|_| elevated)
                .and_then(std::path::Path::parent);
            match shell::open(&target, folder, elevated) {
                Ok(()) => info!(elevated, "search: started an app"),
                Err(err) => warn!(%err, elevated, "search: could not start the app"),
            }
        }
        Job::Locate(path) => {
            if let Err(err) = shell::show_in_folder(&path) {
                warn!(%err, "search: could not open the file location");
            }
        }
    }
}

/// Reads the Start menu's list, keeps it and tells the UI.
fn read() {
    let started = Instant::now();
    let found = shell::start_apps();
    let read_in = started.elapsed();
    info!(
        apps = found.len(),
        ms = read_in.as_millis(),
        "search: index"
    );
    let index = index_of(found, read_in);
    if let Ok(mut current) = INDEX.lock() {
        *current = Some(Arc::new(index));
    }
    if let Ok(mut reading) = READING.lock() {
        *reading = false;
    }
    if let Some(app) = APP.get()
        && let Err(err) = SearchIndexChanged.emit(app)
    {
        warn!(%err, "search: the UI was not told");
    }
    crate::edit::changed();
}

fn index_of(found: Vec<shell::StartApp>, read_in: Duration) -> Index {
    let mut by_dock = HashMap::new();
    let mut by_exe: HashMap<String, Vec<usize>> = HashMap::new();
    let apps: Vec<Entry> = found
        .into_iter()
        .map(|app| Entry {
            folded: fold(&app.name),
            name: app.name,
            app_id: app.app_id,
            exe: app.exe,
        })
        .collect();
    for (at, entry) in apps.iter().enumerate() {
        by_dock.insert(format!("aumid:{}", entry.app_id.to_lowercase()), at);
        if let Some(exe) = &entry.exe {
            by_exe
                .entry(format!("path:{}", exe.to_string_lossy().to_lowercase()))
                .or_default()
                .push(at);
        }
    }
    // Several apps can share a program (browser profiles, web apps): only a
    // single match is sure, as for the dock's names.
    for (key, entries) in by_exe {
        if let [only] = entries.as_slice() {
            by_dock.entry(key).or_insert(*only);
        }
    }
    Index {
        apps,
        by_dock,
        read_in,
        read_at: Instant::now(),
    }
}

/// Everything a query can find: the dock's apps in dock order, then the
/// Start menu's apps the dock doesn't show.
fn candidates(index: Option<&Index>, dock: &[DockAppInfo]) -> Vec<Candidate> {
    let mut taken = vec![false; index.map_or(0, |index| index.apps.len())];
    let mut all = Vec::with_capacity(dock.len() + taken.len());
    for app in dock {
        let entry = index.and_then(|index| {
            let at = *index.by_dock.get(&app.key)?;
            if let Some(taken) = taken.get_mut(at) {
                *taken = true;
            }
            index.apps.get(at)
        });
        let exe = entry
            .and_then(|entry| entry.exe.clone())
            .or_else(|| app.key.strip_prefix("path:").map(PathBuf::from));
        all.push(Candidate {
            id: format!("{DOCK_ID}{}", app.key),
            name: app.name.clone(),
            folded: fold(&app.name),
            program: program_of(exe.as_ref(), &app.key),
            icon: app.key.clone(),
            pinned: app.pinned,
            windows: app.windows.clone(),
            packaged: app
                .key
                .strip_prefix("aumid:")
                .is_some_and(is_packaged_aumid),
            exe,
        });
    }
    if let Some(index) = index {
        for (entry, taken) in index.apps.iter().zip(taken) {
            if taken {
                continue;
            }
            let id = format!("{START_ID}{}", entry.app_id);
            all.push(Candidate {
                icon: id.clone(),
                id,
                name: entry.name.clone(),
                folded: entry.folded.clone(),
                program: program_of(entry.exe.as_ref(), &entry.app_id),
                pinned: false,
                windows: Vec::new(),
                packaged: is_packaged_aumid(&entry.app_id),
                exe: entry.exe.clone(),
            });
        }
    }
    all
}

/// The program's own name: by its file, or by the Start menu's id, which for
/// Windows' own tools ends in it.
fn program_of(exe: Option<&PathBuf>, id: &str) -> Option<String> {
    exe.and_then(|exe| program_name(&exe.to_string_lossy()))
        .or_else(|| program_name(id))
}

fn shown(candidate: &Candidate) -> SearchApp {
    SearchApp {
        id: candidate.id.clone(),
        name: candidate.name.clone(),
        icon: candidate.icon.clone(),
        windows: candidate.windows.clone(),
        packaged: candidate.packaged,
        located: !candidate.packaged && candidate.exe.is_some(),
        pinned: candidate.pinned,
    }
}

/// Windows whose title matches, of apps whose name didn't, best first.
fn window_hits(all: &[Candidate], found: &[usize], query: &str) -> Vec<SearchWindowHit> {
    let folded = fold(query);
    let query = folded.as_str();
    let mut hits: Vec<_> = all
        .iter()
        .enumerate()
        .filter(|(at, _)| !found.contains(at))
        .flat_map(|(_, app)| {
            app.windows.iter().filter_map(move |window| {
                let title = fold(&window.title);
                let rank = rank(&title, query)?;
                Some((rank, title, app, window))
            })
        })
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    hits.into_iter()
        .take(MAX_WINDOWS)
        .map(|(_, _, app, window)| SearchWindowHit {
            window: window.clone(),
            app: app.name.clone(),
            icon: app.icon.clone(),
        })
        .collect()
}

/// What `query` finds now. An empty query finds the dock's pinned apps, or
/// with `all` every app A to Z.
pub fn query(query: &str, all: bool) -> SearchResults {
    let index = INDEX.lock().ok().and_then(|index| index.clone());
    let dock = APPS.lock().map(|apps| apps.clone()).unwrap_or_default();
    let (room, marks) = OPEN
        .lock()
        .ok()
        .and_then(|open| open.as_ref().map(|open| (open.room, open.marks.clone())))
        .unwrap_or_default();
    let candidates = candidates(index.as_deref(), &dock);
    let trimmed = query.trim();
    let (apps, windows) = if trimmed.is_empty() {
        let mut apps: Vec<&Candidate> = if all {
            candidates.iter().collect()
        } else {
            candidates
                .iter()
                .filter(|app| app.pinned)
                .take(MAX_PINNED)
                .collect()
        };
        if all {
            apps.sort_by(|a, b| a.folded.cmp(&b.folded));
        }
        (apps.into_iter().map(shown).collect(), Vec::new())
    } else {
        let found = best(&candidates, trimmed, MAX_APPS);
        let windows = window_hits(&candidates, &found, trimmed);
        let apps = found
            .iter()
            .filter_map(|&at| candidates.get(at))
            .map(shown)
            .collect();
        (apps, windows)
    };
    let calc = calc::evaluate(trimmed, &marks).map(|found| SearchCalc {
        expression: found.expression,
        result: calc::format(found.value, &marks, true),
        copy: calc::format(found.value, &marks, false),
    });
    SearchResults {
        query: query.to_owned(),
        calc,
        apps,
        windows,
        ready: index.is_some(),
        room,
    }
}

/// Every app that can be in the dock, for Edit dock: those the dock shows,
/// `known` ones that were in it, and the Start menu's; one may be named
/// more than once, the surest first. `false` while the Start menu's list
/// is still being read. An app has one ID in the dock and out of it.
pub fn listed(known: &[PinnedApp]) -> (Vec<Listed>, bool) {
    let index = INDEX.lock().ok().and_then(|index| index.clone());
    let index = index.as_deref();
    let dock = APPS.lock().map(|apps| apps.clone()).unwrap_or_default();
    let drawn: HashSet<String> = ICONS
        .lock()
        .map(|icons| icons.iter().map(|icon| icon.key.clone()).collect())
        .unwrap_or_default();
    let of_dock = |key: String, name: String, pinned| {
        let id = id_in(index, &key);
        Listed {
            folded: fold(&name),
            name,
            icon: if drawn.contains(&key) {
                key
            } else {
                id.clone()
            },
            id,
            pinned,
        }
    };
    let shown = dock
        .into_iter()
        .map(|app| of_dock(app.key, app.name, app.pinned));
    let known = known
        .iter()
        .map(|app| of_dock(app.identity.key(), app.name.clone(), false));
    let start = index.into_iter().flat_map(|index| &index.apps).map(|app| {
        let id = format!("{START_ID}{}", app.app_id);
        Listed {
            icon: id.clone(),
            id,
            name: app.name.clone(),
            folded: app.folded.clone(),
            pinned: false,
        }
    });
    (shown.chain(known).chain(start).collect(), index.is_some())
}

/// The ID [`listed`] has for the dock's app with this key.
pub fn id_of(key: &str) -> String {
    let index = INDEX.lock().ok().and_then(|index| index.clone());
    id_in(index.as_deref(), key)
}

fn id_in(index: Option<&Index>, key: &str) -> String {
    index
        .and_then(|index| index.apps.get(*index.by_dock.get(key)?))
        .map_or_else(
            || format!("{DOCK_ID}{key}"),
            |app| format!("{START_ID}{}", app.app_id),
        )
}

/// What to pin for the app with this ID of [`listed`]'s: the one the dock
/// shows, one that was in it, or the Start menu's.
pub fn to_put_in(id: &str, known: &[PinnedApp]) -> Option<PutIn> {
    let index = INDEX.lock().ok().and_then(|index| index.clone());
    let index = index.as_deref();
    let shown = APPS.lock().ok().and_then(|apps| {
        let app = apps.iter().find(|app| id_in(index, &app.key) == id)?;
        Some(PutIn::Shown(app.key.clone()))
    });
    let was_in = || {
        let app = known
            .iter()
            .find(|app| id_in(index, &app.identity.key()) == id)?;
        Some(PutIn::Listed(app.clone()))
    };
    let start = || {
        let app_id = id.strip_prefix(START_ID)?;
        let app = index?.apps.iter().find(|app| app.app_id == app_id)?;
        Some(PutIn::Listed(PinnedApp::listed(
            app.name.clone(),
            app.app_id.clone(),
            app.exe.clone(),
        )))
    };
    shown.or_else(was_in).or_else(start)
}

/// An icon [`icons`] has loaded.
pub fn icon(key: &str) -> Option<String> {
    let open = OPEN.lock().ok()?;
    let icon = open.as_ref()?.icons.get(key)?;
    (!icon.is_empty()).then(|| icon.clone())
}

/// Icons for the results on screen: the Start menu's apps' icons load on
/// the search thread (the dock's apps have theirs already).
pub fn icons(keys: Vec<String>) {
    let Ok(mut open) = OPEN.lock() else {
        return;
    };
    let Some(open) = open.as_mut() else {
        return;
    };
    let (known, wanted): (Vec<String>, Vec<String>) = keys
        .into_iter()
        .filter(|key| key.starts_with(START_ID))
        .partition(|key| open.icons.contains_key(key));
    let ready: Vec<AppIcon> = known
        .into_iter()
        .filter_map(|key| {
            let url = open.icons.get(&key)?.clone();
            Some(AppIcon { key, url })
        })
        .collect();
    if !ready.is_empty() {
        tell_icons(ready);
    }
    if !wanted.is_empty() {
        // Marked as asked for, so a second ask doesn't load them twice.
        for key in &wanted {
            open.icons.insert(key.clone(), String::new());
        }
        let px = icon_px(open.scale);
        let _ = open.jobs.send(Job::Icons(wanted, px));
    }
}

fn load_icons(keys: Vec<String>, px: u32) {
    let started = Instant::now();
    let asked = keys.len();
    let mut first_ms = None;
    let read = |key: String| {
        let app_id = key.strip_prefix(START_ID)?;
        let png = shell::icon_png(&[format!("shell:AppsFolder\\{app_id}")], px)?;
        let url = format!("data:image/png;base64,{}", crate::apps::base64(&png));
        Some(AppIcon { key, url })
    };
    in_parts(keys, ICONS_EVERY, read, |loaded| {
        first_ms.get_or_insert_with(|| started.elapsed().as_millis());
        if let Ok(mut open) = OPEN.lock()
            && let Some(open) = open.as_mut()
        {
            for icon in &loaded {
                open.icons.insert(icon.key.clone(), icon.url.clone());
            }
        }
        tell_icons(loaded);
    });
    let ms = started.elapsed().as_millis();
    debug!(asked, first_ms, ms, "search: icons read");
}

fn tell_icons(icons: Vec<AppIcon>) {
    if let Some(app) = APP.get()
        && let Err(err) = SearchIconsAdded(icons).emit(app)
    {
        warn!(%err, "search: icons not sent");
    }
}

/// Hands `job` to the search thread, or to a thread of its own if search
/// has none (it closed in the meantime).
fn send(job: Job) {
    let job = match OPEN.lock().ok().as_ref().and_then(|open| open.as_ref()) {
        Some(open) => match open.jobs.send(job) {
            Ok(()) => return,
            Err(mpsc::SendError(job)) => job,
        },
        None => job,
    };
    let spawned = std::thread::Builder::new()
        .name("search".into())
        .spawn(move || {
            let (jobs, received) = mpsc::channel();
            let _ = jobs.send(job);
            drop(jobs);
            work(&received);
        });
    if let Err(err) = spawned {
        warn!(%err, "search: could not do what was chosen");
    }
}

/// How an app is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// Its last used window comes forward, or it starts.
    Open,
    /// Another copy starts.
    Another,
    /// It starts as administrator (Windows asks first).
    Elevated,
}

/// Enter or a click in search: the choice is handed on while search still
/// has the keyboard, so what opens can take the front, then search closes
/// without taking the keyboard back. A copied result gives the keyboard
/// back to where it was.
pub fn choose(choice: SearchChoice) {
    match choice {
        SearchChoice::Copy { text } => {
            info!(choice = "copy", "search: chosen");
            crate::panel::close_search(true);
            copy(text);
        }
        SearchChoice::Window { id } => {
            info!(choice = "window", "search: chosen");
            crate::apps::focus_window(&id);
            crate::panel::close_search(false);
        }
        SearchChoice::Open { id } => open_app(&id, How::Open),
        SearchChoice::NewWindow { id } => open_app(&id, How::Another),
        SearchChoice::Elevated { id } => open_app(&id, How::Elevated),
        SearchChoice::Location { id } => {
            info!(choice = "file location", "search: chosen");
            if let Some(exe) = exe_of(&id) {
                send(Job::Locate(exe));
            } else {
                debug!("search: no file location for that app");
            }
            crate::panel::close_search(false);
        }
        SearchChoice::Pin { id } => pin(&id, true),
        SearchChoice::Unpin { id } => pin(&id, false),
    }
}

/// The results are asked for again once the dock's apps have changed: a
/// pin or an unpin shows in them (the menu's words, the pinned apps).
static ASK_AGAIN: AtomicBool = AtomicBool::new(false);

/// "Pin to dock" (`on`) or "Unpin from dock" for a result, in the Scene
/// that is on, as the app's menu in the dock does it. Search stays open:
/// the user may pin another.
fn pin(id: &str, on: bool) {
    let dock = id.starts_with(DOCK_ID);
    info!(on, dock, "search: pin chosen");
    if let Some(key) = id.strip_prefix(DOCK_ID) {
        ASK_AGAIN.store(true, Ordering::SeqCst);
        crate::apps::pin_shown(key.to_owned(), on);
    } else if let Some(app_id) = id.strip_prefix(START_ID).filter(|_| on) {
        let index = INDEX.lock().ok().and_then(|index| index.clone());
        let entry = index.as_deref().and_then(|index| {
            let found = index.apps.iter().find(|entry| entry.app_id == app_id)?;
            Some((found.name.clone(), found.exe.clone()))
        });
        let Some((name, exe)) = entry else {
            debug!("search: that app is no longer in the Start menu's list");
            return;
        };
        ASK_AGAIN.store(true, Ordering::SeqCst);
        crate::apps::pin_listed(PinnedApp::listed(name, app_id.to_owned(), exe));
    }
}

/// The dock's apps changed. After a pin or an unpin from search, the page
/// asks for its results again; at any other time nothing happens here.
pub fn apps_changed(app: &AppHandle) {
    if ASK_AGAIN.swap(false, Ordering::SeqCst)
        && let Err(err) = SearchIndexChanged.emit(app)
    {
        warn!(%err, "search: the page was not told to ask again after a pin");
    }
}

fn open_app(id: &str, how: How) {
    let dock = id.starts_with(DOCK_ID);
    info!(?how, dock, "search: chosen");
    if let Some(key) = id.strip_prefix(DOCK_ID) {
        // As the dock does: a click with Ctrl brings the last used window
        // forward, or starts it (Ctrl+Shift: as administrator).
        let running = APPS.lock().is_ok_and(|apps| {
            apps.iter()
                .any(|app| app.key == key && !app.windows.is_empty())
        });
        let click = |shift| ClickInput {
            ctrl: true,
            shift,
            middle: false,
            seen_running: running,
        };
        match how {
            How::Open => crate::apps::press(key.to_owned(), click(false)),
            How::Elevated => crate::apps::press(key.to_owned(), click(true)),
            How::Another => crate::apps::launch(key.to_owned()),
        }
    } else if let Some(app_id) = id.strip_prefix(START_ID) {
        let elevated = how == How::Elevated;
        send(Job::Start {
            app_id: app_id.to_owned(),
            exe: if elevated { exe_of(id) } else { None },
            elevated,
        });
    }
    crate::panel::close_search(false);
}

/// The program of the app with this result id, unless it is packaged.
fn exe_of(id: &str) -> Option<PathBuf> {
    let index = INDEX.lock().ok().and_then(|index| index.clone());
    let dock = APPS.lock().map(|apps| apps.clone()).unwrap_or_default();
    candidates(index.as_deref(), &dock)
        .into_iter()
        .find(|app| app.id == id && !app.packaged)
        .and_then(|app| app.exe)
}

/// Copies a result, on a thread of its own: taking the clipboard can wait
/// on the app that holds it.
pub fn copy(text: String) {
    let copying = std::thread::Builder::new()
        .name("search copy".into())
        .spawn(move || match crate::local::clipboard::put(&text) {
            Ok(()) => info!("search: result copied"),
            Err(err) => warn!(%err, "search: could not copy the result"),
        });
    if let Err(err) = copying {
        warn!(%err, "search: could not copy the result");
    }
}
