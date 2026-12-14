//! Other apps' tray icons, mirrored (docs/tray-research.md, option b).
//!
//! One thread owns the UI Automation client (`kaleo_core::win::tray_icons`)
//! and sleeps on a channel. Windows' events (an icon came, went or changed
//! its tooltip) only post to it; the thread waits a moment for the rest of
//! a burst, reads the icons once and tells the dock if the list changed.
//! Clicks from the dock go through the same thread. Every call into
//! Explorer has Windows' two-second limit, and nothing else in the app
//! ever waits on this thread, so a hung Explorer can't stall the dock or
//! its watchdog.
//!
//! The log says how many icons there are, never their tooltips, which can
//! hold message counts or account names.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use kaleo_core::tray::Wake;
use kaleo_core::tray_pictures::{Record, pair};
use kaleo_core::win::tray_icons::{TrayIcon, TrayIcons, program_icon, records};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::ipc::{MirroredIcon, TrayIconsChanged};

/// How long the thread waits for the rest of a burst of events.
const SETTLE: Duration = Duration::from_millis(120);

/// The program icon's size when Windows kept no picture: sharp at 20 px up
/// to 150%.
const PROGRAM_ICON_PX: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    /// Windows said something changed.
    Changed,
    /// Explorer restarted: find its notification area again.
    Rebind,
    Click(u32),
    Menu(u32),
}

static SENDER: OnceLock<Mutex<Sender<Message>>> = OnceLock::new();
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
    bind(&mut client);
    refresh(app, &mut client, &mut pictures);

    while let Ok(first) = messages.recv() {
        let mut batch = vec![first];
        if matches!(first, Message::Changed | Message::Rebind) {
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
        if batch.contains(&Message::Rebind) {
            bind(&mut client);
        }
        if batch
            .iter()
            .any(|message| matches!(message, Message::Changed | Message::Rebind))
        {
            refresh(app, &mut client, &mut pictures);
        }
        for message in batch {
            match message {
                Message::Click(id) => report("click", client.click(id)),
                Message::Menu(id) => report("menu", client.open_menu(id)),
                Message::Changed | Message::Rebind => {}
            }
        }
    }
}

fn bind(client: &mut TrayIcons) {
    if let Err(err) = client.bind() {
        // Explorer isn't there (yet): `TaskbarCreated` brings a rebind.
        warn!(%err, "tray icons: Explorer's notification area not found");
    }
}

fn report(what: &str, outcome: windows::core::Result<bool>) {
    match outcome {
        Ok(true) => info!(what, "tray icons: forwarded"),
        Ok(false) => info!(what, "tray icons: that icon has gone"),
        Err(err) => warn!(what, %err, "tray icons: Explorer did not take it"),
    }
}

fn refresh(app: &AppHandle, client: &mut TrayIcons, pictures: &mut Pictures) {
    let icons = match client.read() {
        Ok(Some(icons)) => icons,
        Ok(None) => {
            debug!("tray icons: woke, nothing changed");
            return;
        }
        Err(err) => {
            warn!(%err, "tray icons: Explorer did not answer");
            return;
        }
    };
    let view = pictures.view(&icons);
    info!(
        icons = view.len(),
        pictures = view.iter().filter(|icon| icon.picture.is_some()).count(),
        "tray icons: changed"
    );
    if let Ok(mut current) = CURRENT.lock() {
        current.clone_from(&view);
    }
    if let Err(err) = TrayIconsChanged(view).emit(app) {
        warn!(%err, "tray icons: the dock was not told");
    }
}

/// The pictures found so far, by icon id. An icon keeps its picture while
/// Explorer keeps the icon; one without is looked for again on the next
/// change (its app may have registered with Windows since).
#[derive(Default)]
struct Pictures {
    by_icon: HashMap<u32, String>,
    /// Program icons already drawn, by path.
    programs: HashMap<String, Option<String>>,
}

impl Pictures {
    fn view(&mut self, icons: &[TrayIcon]) -> Vec<MirroredIcon> {
        self.by_icon
            .retain(|id, _| icons.iter().any(|icon| icon.id == *id));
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
            .map(|icon| MirroredIcon {
                id: icon.id,
                name: icon.name.clone(),
                picture: self.by_icon.get(&icon.id).cloned(),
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
