//! The dock's tone: Light or Dark ink picked from the wallpaper behind the
//! dock, Windows' app theme where the wallpaper doesn't decide (Auto), or the
//! one the user asked for (`crate::glass`).
//!
//! A thread sleeps on a channel and wakes only when asked: when the dock is
//! placed somewhere new (start, a monitor or display change, a new size),
//! when Windows broadcasts a settings change, which is how a new wallpaper,
//! a slideshow step or a new app theme arrives, and when Kaleo itself has
//! changed the wallpaper: Windows broadcasts nothing for that one. No
//! polling. The picked tone goes to every web view as its
//! `prefers-color-scheme` and to the native shadow. It is the desk's: where
//! the dock or the widgets can't be read in it, the dock takes the other one
//! and so do the widgets, all together, or their glass gets thicker
//! (`crate::glass`).
//!
//! A popup (a menu, the previews, the tooltip, a dragged app's tile) is
//! over windows rather than the wallpaper, so it picks its own look just
//! before it shows: `look_behind` reads the screen where it will be, cell
//! by cell, and `kaleo_core::glass::popup_look` chooses its tone and, where
//! its texts can't be read otherwise, how much glass/guard. Its UI sets it on
//! its root (`data-tone`, `data-guarded`), over the default above.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::glass::{PopupLook, desk_look, popup_look};
use kaleo_core::tone::Tone;
use kaleo_core::widgets::WidgetKind;
use kaleo_core::win::{screen, theme, wallpaper::Sampler};
use tauri::{AppHandle, Manager, Theme, WebviewWindow};
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::ipc::GlassLook;

/// The cells a popup's backdrop is averaged over, in DIP: about the reach
/// of Windows' blur behind it, so a cell is what the glass mixes into one.
const CELL_DIP: f64 = 16.0;

/// What the thread should look at: the dock's monitor and its glass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Request {
    monitor: Rect,
    area: Rect,
}

struct Worker {
    sender: Sender<Request>,
    last: Option<Request>,
}

static WORKER: OnceLock<Mutex<Worker>> = OnceLock::new();

/// 0 until the first pick, then 1 for Light and 2 for Dark.
static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Starts the thread. It reads nothing until the dock is first placed.
pub fn start(app: &AppHandle) {
    let (sender, requests) = channel();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("tone".into())
        .spawn(move || run(&app, &requests));
    match spawned {
        Ok(_) => {
            let _ = WORKER.set(Mutex::new(Worker { sender, last: None }));
        }
        Err(err) => warn!(%err, "tone: no thread; the dock follows Windows' app theme"),
    }
}

/// The dock is placed: looks again if it moved or changed size.
pub fn placed(monitor: Rect, area: Rect) {
    send(Some(Request { monitor, area }));
}

/// Windows changed a setting (a wallpaper, the app theme): looks again
/// where the dock already is.
pub fn settings_changed() {
    send(None);
}

/// Kaleo has changed the wallpaper: a Scene's is up, or the user's own is
/// back.
pub fn wallpaper_changed() {
    send(None);
}

fn send(request: Option<Request>) {
    let Some(worker) = WORKER.get() else {
        return;
    };
    let Ok(mut worker) = worker.lock() else {
        return;
    };
    let request = match request {
        Some(request) if worker.last == Some(request) => return,
        Some(request) => request,
        None => match worker.last {
            Some(last) => last,
            None => return,
        },
    };
    worker.last = Some(request);
    let _ = worker.sender.send(request);
}

fn run(app: &AppHandle, requests: &Receiver<Request>) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut sampler = Sampler::default();
    while let Ok(mut request) = requests.recv() {
        // A burst of requests (a broadcast storm, a drag across monitors):
        // only the latest matters.
        while let Ok(newer) = requests.try_recv() {
            request = newer;
        }
        let behind = sampler.behind(request.monitor, request.area);
        let apps_dark = theme::apps_use_dark();
        let look = desk_look(crate::glass::settings(), behind, apps_dark);
        let (tone, reason, contrast) = (look.tone, look.reason, look.contrast);
        let Request { monitor, area } = request;
        let again = crate::glass::looked(app, &sampler, monitor, area, tone, apps_dark);
        let code = if tone.is_dark() { 2 } else { 1 };
        let toned = CURRENT.swap(code, Ordering::SeqCst) != code;
        if toned {
            info!(
                ?tone,
                ?reason,
                light_contrast = contrast[0],
                dark_contrast = contrast[1],
                apps_dark,
                "tone: picked"
            );
        } else {
            debug!(?tone, ?reason, ?contrast, "tone: unchanged");
        }
        if toned || again {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || apply(&handle, toned.then_some(tone)));
        }
    }
}

/// Gives every web view a new `tone`, and lets the dock and the widgets see
/// whether they can be read where they are.
fn apply(app: &AppHandle, tone: Option<Tone>) {
    if let Some(tone) = tone {
        for window in app.webview_windows().values() {
            if window.label() != crate::dock::LABEL {
                give(window, tone);
            }
        }
    }
    settle_dock(app, None);
    crate::widgets::desk_changed();
}

fn give(window: &WebviewWindow, tone: Tone) {
    if let Err(err) = window.set_theme(Some(theme_for(tone))) {
        warn!(%err, label = window.label(), "tone: a window kept its old tone");
    }
}

/// The dock looks whether it can be read, with the widgets `docked` in it
/// (`None`: the ones it had). Its page and its shadow take its tone. Main
/// thread.
pub fn settle_dock(app: &AppHandle, docked: Option<Vec<WidgetKind>>) {
    let toned = crate::glass::settle_dock(app, docked);
    // Other apps' tray icons are judged against the dock's glass as it is
    // now: a new wallpaper, style or guard can change that without the
    // tone changing.
    crate::tray_icons::look_changed();
    if !toned {
        return;
    }
    if let Some(window) = app.get_webview_window(crate::dock::LABEL) {
        give(&window, dock());
    }
    crate::dock::tone_changed();
}

/// The dock's own tone.
pub fn dock() -> Tone {
    crate::glass::dock_tone().unwrap_or_else(current)
}

fn theme_for(tone: Tone) -> Theme {
    if tone.is_dark() {
        Theme::Dark
    } else {
        Theme::Light
    }
}

/// The desk's tone now: the picked one, or Windows' app theme before the first
/// pick or if the thread could not start.
pub fn current() -> Tone {
    match CURRENT.load(Ordering::SeqCst) {
        1 => Tone::Light,
        2 => Tone::Dark,
        _ => {
            let apps_dark = theme::apps_use_dark();
            let asked = crate::glass::settings().tone.asked(apps_dark);
            asked.unwrap_or(Tone::from_dark(apps_dark))
        }
    }
}

/// The theme the window `label` starts with, if it is made later (the
/// previews, a menu, the dock's page after it was lost).
pub fn window_theme(label: &str) -> Theme {
    theme_for(if label == crate::dock::LABEL {
        dock()
    } else {
        current()
    })
}

/// A cell's side at `scale`, in pixels.
pub fn cell(scale: f64) -> u32 {
    u32::try_from(to_px(CELL_DIP, scale)).unwrap_or(16).max(1)
}

/// The look for a popup about to show at `rect` (physical pixels): read
/// from the screen there, which must not hold the popup itself (it is
/// hidden or veiled). While the surfaces are solid the popup is too, and
/// takes the dock's tone; if the screen can't be read, Windows' app theme
/// with guard. Where Windows' blur stays black, the popups that have it are
/// solid as well (`popup_blur`). `what` is the popup's name: its own texts are the ones that
/// have to be read there.
pub fn look_behind(rect: Rect, scale: f64, what: &'static str) -> GlassLook {
    if crate::solid::wanted() {
        return GlassLook {
            dark: current().is_dark(),
            guard: 0,
        };
    }
    let started = Instant::now();
    let cell = cell(scale);
    let cells = screen::cells_in(rect, cell);
    let settings = crate::glass::settings();
    let apps_dark = theme::apps_use_dark();
    let PopupLook { look, worst } =
        popup_look(settings, &cells, apps_dark, what, crate::glass::scene());
    let read_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    debug!(
        what,
        tone = ?look.tone,
        guard = look.guard.is_some(),
        worst,
        percent = look.guard,
        cells = cells.len(),
        read_us,
        "popup tone: picked"
    );
    let look = GlassLook {
        dark: look.tone.is_dark(),
        guard: look.guard.unwrap_or(0),
    };
    let look = crate::popup_blur::look(what, look);
    crate::popup_blur::behind(what, rect, cell, cells, look);
    look
}
