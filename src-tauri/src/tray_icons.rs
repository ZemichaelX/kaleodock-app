//! Other apps' tray icons, mirrored (docs/tray-research.md, option b).
//!
//! One thread owns the UI Automation client (`kaleo_core::win::tray_icons`)
//! and sleeps on a channel. Windows' events (an icon came, went or changed
//! its tooltip) only post to it; the thread waits a moment for the rest of
//! a burst, reads the icons once and tells the dock if the list changed.
//! It also works at a few set moments, never on a repeating timer: it
//! reads once shortly after each change, and in the 20 s after it starts
//! watching an Explorer it watches it again a few times. A new Explorer's
//! notification area sends no events to a watch set up while it starts
//! (CI: an icon whose app ended stayed), and apps add their icons back over
//! those seconds. When Explorer is still starting, finding its
//! notification area is retried a few times.
//! Clicks from the dock go through the same thread. Every call into
//! Explorer has Windows' two-second limit, and nothing else in the app
//! ever waits on this thread, so a hung Explorer can't stall the dock or
//! its watchdog.
//!
//! The log says how many icons there are, never their tooltips, which can
//! hold message counts or account names.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::tray::Wake;
use kaleo_core::tray_pictures::{Record, pair, tooltip};
use kaleo_core::win::tray_icons::{TrayIcon, TrayIcons, program_icon, records};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::ipc::{MirroredIcon, TrayIconsChanged};

/// How long the thread waits for the rest of a burst of events.
const SETTLE: Duration = Duration::from_millis(120);

/// After a watched window closes, a read this much later (one for a
/// whole burst). Windows raises no event when a tray icon goes while the
/// taskbar is hidden (CI), and an app that ends closes its windows; by
/// then it has usually taken its icon away. The windows watched are the
/// top-level ones there were when the icons last changed: an app's own,
/// which hold its icon, but not the tooltips, menus and popups that come
/// and go after (CI: those woke the thread 3 times in 10 idle seconds).
const AFTER_CLOSE: Duration = Duration::from_millis(500);

/// After a change, one more read this much later.
const RECHECK: Duration = Duration::from_millis(600);

/// After binding to an Explorer, binds again (and reads) at these moments.
const REBIND_AFTER: [Duration; 4] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
];

/// Waits between tries to find a starting Explorer's notification area
/// (31 s in all); after the last, the next `TaskbarCreated` tries again.
const BIND_RETRIES: [Duration; 7] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(16),
];

/// The program icon's size when Windows kept no picture: sharp at 20 px up
/// to 150%.
const PROGRAM_ICON_PX: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    /// Windows said something changed.
    Changed,
    /// Explorer restarted: find its notification area again.
    Rebind,
    /// Another program's window closed: an icon may have gone with it.
    WindowClosed,
    Click(u32),
    Menu(u32),
}

static SENDER: OnceLock<Mutex<Sender<Message>>> = OnceLock::new();
/// The windows whose closing may take an icon away (see [`AFTER_CLOSE`]).
static WATCHED: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
/// What the dock shows now, for `get_tray_icons`.
static CURRENT: Mutex<Vec<MirroredIcon>> = Mutex::new(Vec::new());

/// Starts the thread; it reads the icons once and tells the dock.
pub fn start(app: &AppHandle) {
    #[cfg(feature = "bench")]
    if crate::bench::no_tray_icons() {
        return;
    }
    let (sender, messages) = channel();
    let wakes = sender.clone();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("tray-icons".into())
        .spawn(move || run(&app, &wakes, &messages));
    match spawned {
        Ok(_) => {
            let _ = SENDER.set(Mutex::new(sender));
            kaleo_core::win::apps::on_window_closed(Arc::new(|hwnd| {
                let watched = WATCHED
                    .lock()
                    .is_ok_and(|mut watched| watched.as_mut().is_some_and(|set| set.remove(&hwnd)));
                if watched {
                    send(Message::WindowClosed);
                }
            }));
        }
        Err(err) => warn!(%err, "tray icons: no thread, so no other apps' icons"),
    }
}

fn send(message: Message) {
    if let Some(sender) = SENDER.get()
        && let Ok(sender) = sender.lock()
    {
        let _ = sender.send(message);
    }
}

/// Explorer restarted (`TaskbarCreated`).
pub fn rebind() {
    send(Message::Rebind);
}

/// A click on a mirrored icon: `menu` for the right button.
pub fn click(id: u32, menu: bool) {
    send(if menu {
        Message::Menu(id)
    } else {
        Message::Click(id)
    });
}

/// The icons now, for a page that (re)loads.
pub fn current() -> Vec<MirroredIcon> {
    CURRENT
        .lock()
        .map(|icons| icons.clone())
        .unwrap_or_default()
}

fn run(app: &AppHandle, wakes: &Sender<Message>, messages: &Receiver<Message>) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life, and the client lives and dies on this thread.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let wake: Wake = {
        let sender = Mutex::new(wakes.clone());
        Arc::new(move || {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(Message::Changed);
            }
        })
    };
    let mut client = match TrayIcons::new(wake) {
        Ok(client) => client,
        Err(err) => {
            warn!(%err, "tray icons: no UI Automation, so no other apps' icons");
            return;
        }
    };
    let mut pictures = Pictures::default();
    let mut plan = Plan::default();
    plan.bind(&mut client, Bind::Fresh(0), Instant::now());
    refresh(app, &mut client, &mut pictures, &mut plan);

    loop {
        let first = match plan.next() {
            None => match messages.recv() {
                Ok(message) => Some(message),
                Err(_) => return,
            },
            Some(at) => match messages.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        let mut batch: Vec<Message> = first.into_iter().collect();
        if batch
            .iter()
            .any(|message| matches!(message, Message::Changed | Message::Rebind))
        {
            // The rest of the burst: an icon that comes usually brings a
            // structure event and a few name events.
            loop {
                match messages.recv_timeout(SETTLE) {
                    Ok(message) => batch.push(message),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
        let now = Instant::now();
        let mut read = batch
            .iter()
            .any(|message| matches!(message, Message::Changed | Message::Rebind));
        if batch.contains(&Message::Rebind) {
            plan.bind(&mut client, Bind::Fresh(0), now);
        } else if let Some(bind) = plan.bind_due(now) {
            plan.bind(&mut client, bind, now);
            read = true;
        }
        if batch.contains(&Message::WindowClosed) {
            plan.read_at(now + AFTER_CLOSE);
        }
        read |= plan.reads_due(now);
        if read {
            refresh(app, &mut client, &mut pictures, &mut plan);
        }
        for message in batch {
            match message {
                Message::Click(id) => report("click", client.click(id)),
                Message::Menu(id) => report("menu", client.open_menu(id)),
                Message::Changed | Message::Rebind | Message::WindowClosed => {}
            }
        }
    }
}

/// A bind the thread plans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bind {
    /// A new Explorer (or the first), at this try.
    Fresh(usize),
    /// The same Explorer again, the nth time after a fresh bind.
    Again(usize),
}

/// The thread's set moments: the next bind, and the next reads.
#[derive(Default)]
struct Plan {
    bind: Option<(Instant, Bind)>,
    reads: Vec<Instant>,
}

impl Plan {
    fn next(&self) -> Option<Instant> {
        self.bind
            .map(|(at, _)| at)
            .into_iter()
            .chain(self.reads.iter().copied())
            .min()
    }

    /// Finds Explorer's notification area and plans what comes next: the
    /// next try if it isn't there yet, else the next watch again.
    fn bind(&mut self, client: &mut TrayIcons, bind: Bind, now: Instant) {
        self.bind = None;
        let fresh = matches!(bind, Bind::Fresh(_));
        match (client.bind(fresh), bind) {
            (Ok(()), Bind::Fresh(attempt)) => {
                info!(attempt, "tray icons: watching Explorer's notification area");
                self.plan(REBIND_AFTER.first(), now, Bind::Again(0));
            }
            (Ok(()), Bind::Again(nth)) => {
                debug!(
                    nth,
                    "tray icons: watching Explorer's notification area again"
                );
                let next = nth + 1;
                let wait = REBIND_AFTER
                    .get(next)
                    .zip(REBIND_AFTER.get(nth))
                    .map(|(at, done)| at.saturating_sub(*done));
                self.plan(wait.as_ref(), now, Bind::Again(next));
            }
            (Err(err), Bind::Fresh(attempt)) => {
                if let Some(wait) = BIND_RETRIES.get(attempt) {
                    debug!(%err, attempt, "tray icons: Explorer's notification area not there yet");
                    self.bind = Some((now + *wait, Bind::Fresh(attempt + 1)));
                } else {
                    // `TaskbarCreated` brings a rebind.
                    warn!(%err, "tray icons: Explorer's notification area not found");
                }
            }
            // The watch it had is gone too: start over as for a new
            // Explorer, which this may well be.
            (Err(err), Bind::Again(_)) => {
                debug!(%err, "tray icons: Explorer's notification area gone");
                self.bind = BIND_RETRIES
                    .first()
                    .map(|wait| (now + *wait, Bind::Fresh(1)));
            }
        }
    }

    fn plan(&mut self, wait: Option<&Duration>, now: Instant, bind: Bind) {
        self.bind = wait.map(|wait| (now + *wait, bind));
    }

    /// The bind that is due, if one is.
    fn bind_due(&mut self, now: Instant) -> Option<Bind> {
        let (at, bind) = self.bind?;
        (at <= now).then(|| {
            self.bind = None;
            bind
        })
    }

    /// Whether a planned read is due; drops the ones that are.
    fn reads_due(&mut self, now: Instant) -> bool {
        let before = self.reads.len();
        self.reads.retain(|at| *at > now);
        self.reads.len() != before
    }

    fn recheck(&mut self, now: Instant) {
        self.read_at(now + RECHECK);
    }

    /// A read by `at`, unless one is planned already by then.
    fn read_at(&mut self, at: Instant) {
        if !self.reads.iter().any(|planned| *planned <= at) {
            self.reads.push(at);
        }
    }
}

fn report(what: &str, outcome: windows::core::Result<bool>) {
    match outcome {
        Ok(true) => info!(what, "tray icons: forwarded"),
        Ok(false) => info!(what, "tray icons: that icon has gone"),
        Err(err) => warn!(what, %err, "tray icons: Explorer did not take it"),
    }
}

fn refresh(app: &AppHandle, client: &mut TrayIcons, pictures: &mut Pictures, plan: &mut Plan) {
    let heard = client.heard();
    let icons = match client.read() {
        Ok(Some(icons)) => icons,
        Ok(None) => {
            debug!(
                structure = heard.structure,
                names = heard.names,
                "tray icons: woke, nothing changed"
            );
            return;
        }
        Err(err) => {
            warn!(%err, "tray icons: Explorer did not answer");
            return;
        }
    };
    plan.recheck(Instant::now());
    watch_windows(!icons.is_empty());
    let view = pictures.view(&icons);
    info!(
        icons = view.len(),
        pictures = view.iter().filter(|icon| icon.picture.is_some()).count(),
        structure = heard.structure,
        names = heard.names,
        "tray icons: changed"
    );
    if let Ok(mut current) = CURRENT.lock() {
        current.clone_from(&view);
    }
    if let Err(err) = TrayIconsChanged(view).emit(app) {
        warn!(%err, "tray icons: the dock was not told");
    }
}

/// Watches the top-level windows there are now (see [`AFTER_CLOSE`]), or
/// none when no icon is mirrored.
fn watch_windows(any_icons: bool) {
    let windows = any_icons.then(|| {
        kaleo_core::win::apps::top_level_windows()
            .into_iter()
            .collect::<HashSet<_>>()
    });
    if let Ok(mut watched) = WATCHED.lock() {
        *watched = windows;
    }
}

/// The pictures found so far, by icon id. An icon keeps its picture while
/// Explorer keeps the icon; one without is looked for again on the next
/// change (its app may have registered with Windows since). Also the name
/// each icon had when the dock first saw it, which Windows puts before
/// the tooltip once it changes ([`tooltip`]).
#[derive(Default)]
struct Pictures {
    by_icon: HashMap<u32, String>,
    first_names: HashMap<u32, String>,
    /// Program icons already drawn, by path.
    programs: HashMap<String, Option<String>>,
}

impl Pictures {
    fn view(&mut self, icons: &[TrayIcon]) -> Vec<MirroredIcon> {
        self.by_icon
            .retain(|id, _| icons.iter().any(|icon| icon.id == *id));
        self.first_names
            .retain(|id, _| icons.iter().any(|icon| icon.id == *id));
        for icon in icons {
            self.first_names
                .entry(icon.id)
                .or_insert_with(|| icon.name.clone());
        }
        let missing: Vec<&TrayIcon> = icons
            .iter()
            .filter(|icon| !self.by_icon.contains_key(&icon.id))
            .collect();
        if !missing.is_empty() {
            let found = records();
            let (records, snapshots): (Vec<Record>, Vec<Option<Vec<u8>>>) =
                found.into_iter().unzip();
            let names: Vec<&str> = missing.iter().map(|icon| icon.name.as_str()).collect();
            for (icon, index) in missing.iter().zip(pair(&names, &records)) {
                let Some(index) = index else { continue };
                let picture = snapshots[index]
                    .as_deref()
                    .map(data_url)
                    .or_else(|| self.program(&records[index].executable));
                if let Some(picture) = picture {
                    self.by_icon.insert(icon.id, picture);
                }
            }
        }
        icons
            .iter()
            .map(|icon| {
                let first = self.first_names.get(&icon.id).map_or("", String::as_str);
                MirroredIcon {
                    id: icon.id,
                    name: tooltip(&icon.name, first).to_owned(),
                    picture: self.by_icon.get(&icon.id).cloned(),
                }
            })
            .collect()
    }

    fn program(&mut self, executable: &str) -> Option<String> {
        if executable.is_empty() {
            return None;
        }
        self.programs
            .entry(executable.to_owned())
            .or_insert_with(|| program_icon(executable, PROGRAM_ICON_PX).map(|png| data_url(&png)))
            .clone()
    }
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", crate::apps::base64(png))
}
