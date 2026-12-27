//! What is behind a dock that can lie over windows (KD-404).
//!
//! With Hide on Always or In the way the dock keeps no room of its own: it
//! comes in over whatever is there. Its ink was picked from the wallpaper
//! all the same, so over a dark window on a light wallpaper its clock and
//! its tray stood there in dark ink on dark (the owner's PC, 26 December).
//!
//! - Before each reveal, while the glass is away past the screen's edge,
//!   the screen is read at the glass's place: one copy of that strip, on
//!   the main thread, before the slide begins. The dock's own rule then
//!   reads it in the wallpaper's place (`kaleo_core::glass::Behind`). A
//!   reveal that begins while the glass is still on its way out reads
//!   nothing and keeps the look it has: the dock itself would be in the
//!   picture.
//! - While it shows, a watch tells when the window behind may have changed
//!   (`kaleo_core::win::behind`). The same window in the same place:
//!   nothing. No window any more: the wallpaper, at once. Another window:
//!   once it stands still (`kaleo_core::glass::comes`) it is read through
//!   the dock's own glass and around it (`kaleo_core::glass::beside`), and
//!   the dock takes the look it would have come in with (KD-470). The dock
//!   doesn't move, blink or leave a screen recording for it. Only where
//!   that can't be read it gets the glass that reads over anything.
//! - A window is any that can be seen there, not only an app's own: an Open
//!   or Save dialog, a tool window, a video in a small window (KD-496,
//!   `kaleo_core::glass::stands`).
//! - Nothing polls: a wait runs only from a change until the window has
//!   been read. With Hide on Never nothing is read or watched.
//!
//! All of it is on the main thread.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use kaleo_core::glass::beside::Shot;
use kaleo_core::glass::comes::{Comes, Next};
use kaleo_core::glass::{Behind, Ground, Small, Under};
use kaleo_core::win::behind::{self, BehindWatch};
use kaleo_core::win::{monitor, screen};
use tauri::{AppHandle, Manager};
use tracing::{debug, info};

/// The dock's glass is away past the edge: what is on the screen at its
/// place is what is behind it.
static AWAY: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Tells of a change behind the dock while it shows over windows.
    static WATCH: RefCell<Option<BehindWatch>> = const { RefCell::new(None) };
    /// The window that came behind it and is not read yet.
    static COMES: RefCell<Comes> = RefCell::new(Comes::default());
}

/// The glass has slid out past the edge.
pub fn away() {
    AWAY.store(true, Ordering::SeqCst);
}

/// The glass begins to slide, out (`hidden`) or back in; `over`: the dock
/// can lie over windows (Hide on Always or In the way). Called before
/// anything of the dock is put back on the screen. `true` where the dock's
/// tone changed: the caller, the dock's controller, draws its shadow
/// again.
pub fn slides(app: &AppHandle, hidden: bool, over: bool) -> bool {
    if !over {
        return on_wallpaper(app);
    }
    if hidden {
        // Its look stays while it goes; nobody sees a change behind it.
        stop();
        return false;
    }
    crate::desktop_names::ask(app);
    let toned = AWAY.swap(false, Ordering::SeqCst) && read(app);
    watch(app);
    toned
}

/// Hide was set to Never or away from it, without a slide.
pub fn mode(app: &AppHandle, over: bool) -> bool {
    crate::desktop_names::dock_over(app, over);
    !over && on_wallpaper(app)
}

/// Windows keep clear of the dock from here on: it is read on the
/// wallpaper, as it always was.
fn on_wallpaper(app: &AppHandle) -> bool {
    stop();
    AWAY.store(false, Ordering::SeqCst);
    crate::glass::dock_behind(|_| Behind::Wallpaper) && crate::tone::settle_dock_in_place(app, None)
}

/// Reads the screen where the glass will be. `true` where that changed
/// the dock's tone.
fn read(app: &AppHandle) -> bool {
    let area = crate::glass::dock_area();
    if area.width() <= 0 || area.height() <= 0 {
        return false;
    }
    let started = Instant::now();
    let under = behind::solid(area);
    let seen = screen::pixels_in(area).map(|(bgra, width, height)| {
        let pixels = Small {
            bgra: &bgra,
            width,
            height,
        };
        Ground::seen(pixels, area, scale(app))
    });
    let read = seen.is_some();
    let news = crate::glass::dock_behind(|_| match (seen, under) {
        (Some(ground), under) => Behind::Seen(ground, under),
        // The screen could not be read. With a window there it could be
        // anything; with none it is the wallpaper.
        (None, Some(under)) => Behind::Unread(under),
        (None, None) => Behind::Wallpaper,
    });
    let toned = news && crate::tone::settle_dock_in_place(app, None);
    // How long the dock's reveal waited for it, and nothing of what was
    // read: that is never logged, kept or written.
    debug!(
        read,
        window = under.is_some(),
        news,
        toned,
        ms = started.elapsed().as_secs_f64() * 1000.0,
        "dock: read what is behind it before it comes in"
    );
    toned
}

fn scale(app: &AppHandle) -> f64 {
    app.get_webview_window(crate::dock::LABEL)
        .and_then(|window| window.hwnd().ok())
        .map_or(1.0, monitor::scale_for)
}

fn watch(app: &AppHandle) {
    let area = crate::glass::dock_area();
    WATCH.with_borrow_mut(|watch| {
        if let Some(watch) = watch.as_ref() {
            watch.set_place(area);
            return;
        }
        let told = app.clone();
        *watch = BehindWatch::start(
            area,
            Box::new(move || {
                let handle = told.clone();
                let _ = told.run_on_main_thread(move || changed(&handle));
            }),
        );
        // What changed between the read and the watch's start was told to
        // nobody. From a thread of its own: from here it would run at once,
        // within the dock's work.
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || changed(&handle));
        });
    });
}

fn stop() {
    WATCH.with_borrow_mut(|watch| drop(watch.take()));
    COMES.with_borrow_mut(Comes::stop);
}

/// Windows says something changed behind the dock while it shows.
fn changed(app: &AppHandle) {
    // A word that was on its way when the watch ended.
    if WATCH.with_borrow(Option::is_none) {
        return;
    }
    let now = behind::solid(crate::glass::dock_area());
    let known = crate::glass::dock_under();
    go_on(app, COMES.with_borrow_mut(|comes| comes.heard(known, now)));
}

fn go_on(app: &AppHandle, next: Next) {
    match next {
        Next::Nothing => {}
        Next::Bare => take(app, |was| was.after_change(None), None),
        Next::Wait(token, after) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(after).await;
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || rang(&handle, token));
            });
        }
        Next::Read(under) => {
            read_shown(app, under);
            go_on(app, COMES.with_borrow_mut(Comes::read));
        }
    }
}

/// A wait for a window that came is over.
fn rang(app: &AppHandle, token: u32) {
    if WATCH.with_borrow(Option::is_none) {
        return;
    }
    let now = behind::solid(crate::glass::dock_area());
    let free = !behind::window_in_hand()
        && crate::glass::dock_made().is_none_or(|made| crate::dock::shown(made).is_some());
    go_on(
        app,
        COMES.with_borrow_mut(|comes| comes.rang(token, now, free)),
    );
}

/// Reads the window `under` the dock while the dock shows.
fn read_shown(app: &AppHandle, under: Under) {
    let started = Instant::now();
    let seen = crate::glass::dock_made().and_then(|made| {
        let (shown, monitor) = crate::dock::shown(made)?;
        let area = shown.place(monitor)?;
        let (bgra, ..) = screen::pixels_in(area)?;
        let shot = Shot { bgra: &bgra, area };
        if crate::glass::only_wallpaper(&shown, shot, under.1) {
            return Some(Behind::Clear(under));
        }
        let ground = shown.behind(shot, under.1)?;
        Some(Behind::Seen(ground, Some(under)))
    });
    debug!(
        read = seen.is_some(),
        clear = matches!(seen, Some(Behind::Clear(_))),
        ms = started.elapsed().as_secs_f64() * 1000.0,
        "dock: read the window behind it while it shows"
    );
    let now = seen.unwrap_or(Behind::Unread(under));
    take(app, |_| now, Some(under));
}

/// The dock is on something else from here on, with the window `under` it.
fn take(app: &AppHandle, change: impl FnOnce(Behind) -> Behind, under: Option<Under>) {
    let another = crate::glass::dock_under() != under;
    if crate::glass::dock_behind(change) {
        if another {
            info!(
                window = under.is_some(),
                "dock: another window is behind it, or none any more, while it shows"
            );
        }
        // Not within the dock's own work here, so it hears of its tone.
        crate::tone::settle_dock(app, None);
    }
}
