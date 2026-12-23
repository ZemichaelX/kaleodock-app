//! The dock's tone (Auto): Light or Dark ink picked from the wallpaper behind
//! the dock, Windows' app theme where the wallpaper doesn't decide.
//!
//! A thread sleeps on a channel and wakes only when asked: when the dock is
//! placed somewhere new (start, a monitor or display change, a new size) and
//! when Windows broadcasts a settings change, which is how a new wallpaper,
//! a slideshow step or a new app theme arrives. No polling. The picked tone
//! goes to every web view as its `prefers-color-scheme` and to the native
//! shadow.
//!
//! A popup (a menu, the previews, the tooltip, a dragged app's tile) is
//! over windows rather than the wallpaper, so it picks its own look just
//! before it shows: `look_behind` reads the screen where it will be, cell
//! by cell, and `kaleo_core::tone::pick_patch` chooses its tone and, on a
//! mixed patch, glass/guard. Its UI sets it on its root (`data-tone`,
//! `data-guard`), over the default above.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::tone::{Tone, pick, pick_patch};
use kaleo_core::win::{screen, theme, wallpaper::Sampler};
use tauri::{AppHandle, Manager, Theme};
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
        let (tone, reason, contrast) = pick(behind, apps_dark);
        let code = if tone.is_dark() { 2 } else { 1 };
        if CURRENT.swap(code, Ordering::SeqCst) == code {
            debug!(?tone, ?reason, ?contrast, "tone: unchanged");
            continue;
        }
        info!(
            ?tone,
            ?reason,
            light_contrast = contrast[0],
            dark_contrast = contrast[1],
            apps_dark,
            "tone: picked"
        );
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || apply(&handle, tone));
    }
}

/// Gives every web view the tone, and redraws the dock's shadow for it.
fn apply(app: &AppHandle, tone: Tone) {
    for window in app.webview_windows().values() {
        if let Err(err) = window.set_theme(Some(theme_for(tone))) {
            warn!(%err, label = window.label(), "tone: a window kept its old tone");
        }
    }
    crate::dock::tone_changed();
}

fn theme_for(tone: Tone) -> Theme {
    if tone.is_dark() {
        Theme::Dark
    } else {
        Theme::Light
    }
}

/// The tone now: the picked one, or Windows' app theme before the first
/// pick or if the thread could not start.
pub fn current() -> Tone {
    match CURRENT.load(Ordering::SeqCst) {
        1 => Tone::Light,
        2 => Tone::Dark,
        _ => Tone::from_dark(theme::apps_use_dark()),
    }
}

/// The theme a window made later (the previews, a menu) starts with.
pub fn window_theme() -> Theme {
    theme_for(current())
}

/// The look for a popup about to show at `rect` (physical pixels): read
/// from the screen there, which must not hold the popup itself (it is
/// hidden or veiled). With surfaces solid (transparency effects off, or no
/// blur here) the popup is solid and
/// takes the dock's tone; if the screen can't be read, Windows' app theme
/// with guard. `what` names the popup in the log.
pub fn look_behind(rect: Rect, scale: f64, what: &'static str) -> GlassLook {
    if crate::solid::is_solid() {
        return GlassLook {
            dark: current().is_dark(),
            guard: false,
        };
    }
    let started = Instant::now();
    let cell = u32::try_from(to_px(CELL_DIP, scale)).unwrap_or(16).max(1);
    let cells = screen::cells_in(rect, cell);
    let look = pick_patch(&cells, theme::apps_use_dark());
    let read_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    debug!(
        what,
        tone = ?look.tone,
        guard = look.guard,
        worst = look.worst,
        cells = cells.len(),
        read_us,
        "popup tone: picked"
    );
    GlassLook {
        dark: look.tone.is_dark(),
        guard: look.guard,
    }
}
