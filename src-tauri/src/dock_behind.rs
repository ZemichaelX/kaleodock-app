//! What is behind the dock where it lies over windows (KD-404).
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
//! - A dock that comes without a slide is read too (KD-478): as Kaleo
//!   starts, before its page draws, from beside the taskbar that is still
//!   there (`kaleo_core::glass::comes::beside_what_goes`), and the
//!   watch runs from then on, though nothing is read through its glass
//!   while the taskbar is what lies there (KD-549). Once the taskbar has gone, after a change of
//!   Hide, size, edge or screen, after a full-screen app and once its page
//!   has drawn again it is read as it shows ([`look_again`]).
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
//! - A window that scrolls tells nobody. So while one is behind the dock it
//!   is asked once a second whether the user did anything since the last
//!   read, every 5 s once nobody has for a minute, and only then the
//!   colours behind the texts are read again
//!   (`kaleo_core::glass::comes::Comes::looks`, KD-479). That moves the
//!   patches' colours, never the dock's tone or its glass.
//! - Nothing else polls: a wait runs only from a change until the window has
//!   been read.
//! - With Hide on Never Windows keeps the windows in full size clear of the
//!   dock, and any other can still be dragged under it (KD-524). The same
//!   watch runs, and nothing is read until one reaches 8 DIP into the glass
//!   (`kaleo_core::glass::stands::well_within`). One in full size never
//!   counts there: it lies under the dock only on its way, at a start.
//!
//! All of it is on the main thread.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::appbar::{self, Rect};
use kaleo_core::glass::beside::{Shot, Shown};
use kaleo_core::glass::comes::{Comes, Next, beside_what_goes};
use kaleo_core::glass::{Behind, Ground, Small, Under, stands};
use kaleo_core::win::behind::{self, BehindWatch};
use kaleo_core::win::{monitor, screen, starting};
use tauri::{AppHandle, Manager};
use tracing::{debug, info};
use windows::Win32::Foundation::HWND;

/// The dock's glass is away past the edge: what is on the screen at its
/// place is what is behind it.
static AWAY: AtomicBool = AtomicBool::new(false);

/// The PC is locked; its display is off. The screen can't be read then, or
/// not what the user has on it.
pub static LOCKED: AtomicBool = AtomicBool::new(false);
pub static DISPLAY_OFF: AtomicBool = AtomicBool::new(false);

/// Hide is on Never: Windows keeps the windows in full size clear of the
/// dock, and any other can be dragged under it (KD-524).
static NEVER: AtomicBool = AtomicBool::new(false);
/// So far one has to reach into the glass then, in DIP.
const WELL_WITHIN: f64 = 8.0;

/// From the blur coming in until it is all there and the dock at rest.
const BLUR_IS_THERE: Duration = Duration::from_millis(350);

thread_local! {
    /// The dock's glass, in physical pixels: from the dock itself, since
    /// the tone thread hears of a new place a little later.
    static PLACE: Cell<Rect> = const { Cell::new(Rect { left: 0, top: 0, right: 0, bottom: 0 }) };
    /// Tells of a change behind the dock while it shows over windows.
    static WATCH: RefCell<Option<BehindWatch>> = const { RefCell::new(None) };
    /// The window that came behind it and is not read yet.
    static COMES: RefCell<Comes> = RefCell::new(Comes::default());
    /// When the window behind it was read last.
    static READ: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Whether the dock `hides` at all, or its Hide is on Never.
pub fn hides(hides: bool) {
    NEVER.store(!hides, Ordering::SeqCst);
}

/// The window that is behind the dock now, as far as it counts there.
fn there(app: &AppHandle) -> Option<Under> {
    let glass = PLACE.get();
    if !NEVER.load(Ordering::SeqCst) {
        return behind::solid(glass);
    }
    let by = appbar::to_px(WELL_WITHIN, scale(app));
    let found = behind::solid(stands::well_within(glass, by));
    stands::in_the_band(found, behind::in_full_size)
}

/// The glass has slid out past the edge, or is not drawn on its new one.
pub fn away() {
    AWAY.store(true, Ordering::SeqCst);
}

/// The dock's glass is at `glass` from here on: another edge, size or
/// screen, or the first place it gets. While it shows over windows, what is
/// behind it there is read.
pub fn placed(app: &AppHandle, glass: Rect) {
    if PLACE.replace(glass) != glass && WATCH.with_borrow(Option::is_some) {
        watch(app);
        look_again(app);
    }
}

/// The dock is about to be shown for the first time, over Windows'
/// `taskbar` and the card of a slow start, on `monitor`: a dock that can
/// lie over windows starts with the look for what will be behind it.
///
/// The start doesn't wait for it: a copy of the screen takes up to 50 ms on
/// a PC without a graphics card. It is made on a thread of its own, right
/// beside all of these and the dock itself, so none is in the picture
/// however late it is. The page has a few hundred milliseconds left until
/// its first frame then.
pub fn first_shows(app: &AppHandle, taskbar: Option<HWND>, monitor: Rect) {
    let area = PLACE.get();
    let scale = scale(app);
    let taken = [
        Some(area),
        taskbar.and_then(behind::place_of),
        starting::card(),
    ];
    let taken: Vec<Rect> = taken.into_iter().flatten().collect();
    COMES.with_borrow_mut(|comes| comes.taskbar(true));
    watch(app);
    let Some(from) = beside_what_goes(area, &taken, monitor) else {
        // It is read as it shows, once they have gone. Until then its glass
        // is one that can be read over anything.
        if let Some(under) = behind::solid(area) {
            crate::glass::dock_behind(|_| Behind::Unread(under));
        }
        nothing_first(app);
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let started = Instant::now();
        let now = see(area, from, scale);
        said(&now, area, from, started);
        *first() = First::Read(Some(Found { now, area, from }));
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || crate::tone::settle_dock(&handle, None));
    });
}

/// The dock is about to be shown for the first time, and nothing is read
/// for it before.
pub fn nothing_first(app: &AppHandle) {
    *first() = First::Read(None);
    soon(app, |app| crate::tone::settle_dock(app, None));
}

/// What was read before the dock came in, for the glass at `area`.
struct Found {
    now: Behind,
    area: Rect,
    from: Rect,
}

/// How the read before the dock's first look stands.
enum First {
    /// Not begun, or not back yet.
    Open,
    /// There, or known not to come.
    Read(Option<Found>),
    /// The dock's look has it.
    Taken,
}

fn first() -> MutexGuard<'static, First> {
    static FIRST: Mutex<First> = Mutex::new(First::Open);
    FIRST.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the dock's look may still change with that read: until then its
/// page draws nothing (`crate::glass::GlassView::dock_waits`).
pub fn first_is_open() -> bool {
    !matches!(*first(), First::Taken)
}

/// Takes what was read before the dock came in, if that is not taken yet.
/// Whoever settles the dock's look asks for it: while the web views are
/// made, a word of the dock's page is heard long before what the thread
/// sent here, and the dock came in the wallpaper's look over a window
/// (KD-525). Main thread.
pub fn take_found() {
    let read = {
        let mut first = first();
        if !matches!(*first, First::Read(_)) {
            return;
        }
        std::mem::replace(&mut *first, First::Taken)
    };
    let First::Read(Some(Found { now, area, from })) = read else {
        return;
    };
    // Gone again, moved, or read as it shows: that one counts.
    if WATCH.with_borrow(Option::is_none)
        || PLACE.get() != area
        || crate::glass::dock_under().is_some()
    {
        return;
    }
    // From beside its place it doesn't show the icons that lie there.
    if from == area {
        crate::glass::dock_read(now);
    } else {
        crate::glass::dock_behind(|_| now);
    }
}

/// Whether the dock that starts has not taken over from Windows' taskbar yet.
static OVER_THE_TASKBAR: AtomicBool = AtomicBool::new(true);

pub fn over_the_taskbar() -> bool {
    OVER_THE_TASKBAR.load(Ordering::SeqCst)
}

/// Windows' taskbar has gone from behind the dock that started over it.
pub fn taskbar_gone() {
    OVER_THE_TASKBAR.store(false, Ordering::SeqCst);
    COMES.with_borrow_mut(|comes| comes.taskbar(false));
}

/// The taskbar has gone, or is there again, and the dock shows. With Hide on
/// Never the watch starts here, once the band is the dock's: before that a
/// window in full size still lies under it, and the dock starts in the ink it
/// will have.
pub fn settled(app: &AppHandle) {
    watch(app);
    look_again(app);
}

/// The PC was locked, or its display went off (`dark`), or is back.
pub fn screen_dark(app: &AppHandle, why: &AtomicBool, dark: bool) {
    if why.swap(dark, Ordering::SeqCst) && !dark && !unseen() {
        look_again(app);
    }
}

fn unseen() -> bool {
    LOCKED.load(Ordering::SeqCst) || DISPLAY_OFF.load(Ordering::SeqCst)
}

/// The glass begins to slide, out (`hidden`) or back in. Called before
/// anything of the dock is put back on the screen. `true` where the dock's
/// tone changed: the caller, the dock's controller, draws its shadow
/// again.
pub fn slides(app: &AppHandle, hidden: bool) -> bool {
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

/// Hide was set to Never or away from it, without a slide. `shows`: the
/// dock is there now, so what is behind it counts at once.
pub fn mode(app: &AppHandle, over: bool, shows: bool) -> bool {
    crate::desktop_names::dock_over(app, over);
    let turned = NEVER.swap(!over, Ordering::SeqCst) == over;
    if shows && (turned || WATCH.with_borrow(Option::is_none)) {
        // From or to Never another window may count, with none that moved.
        watch(app);
        look_again(app);
    }
    // To Never most of the time none does: that is seen at once.
    !over && there(app).is_none() && on_wallpaper(app)
}

/// An app took the whole screen: nobody sees the dock, and nothing is
/// watched for it.
pub fn covered() {
    stop();
}

/// The app with the whole screen is gone, and the dock can lie over
/// windows and shows.
pub fn uncovered(app: &AppHandle) {
    watch(app);
    look_again(app);
}

/// The dock has changed itself, or what hid it is gone: what is behind it
/// is read though Windows tells of no change there. Nothing where nothing
/// is watched: while the dock is away.
pub fn look_again(app: &AppHandle) {
    if WATCH.with_borrow(Option::is_none) {
        return;
    }
    soon(app, |app| {
        if WATCH.with_borrow(Option::is_none) {
            return;
        }
        let now = there(app);
        let known = crate::glass::dock_under();
        go_on(
            app,
            COMES.with_borrow_mut(|comes| comes.look_again(known, now)),
        );
    });
}

/// `work` on the main thread, by way of a thread of its own: from the main
/// thread it would run at once, within the dock's work.
fn soon(app: &AppHandle, work: fn(&AppHandle)) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || work(&handle));
    });
}

/// Windows keep clear of the dock: it is read on the wallpaper.
fn on_wallpaper(app: &AppHandle) -> bool {
    crate::glass::dock_behind(|_| Behind::Wallpaper) && crate::tone::settle_dock_in_place(app, None)
}

/// Reads the screen where the glass will be. `true` where that changed
/// the dock's tone.
fn read(app: &AppHandle) -> bool {
    let area = PLACE.get();
    if area.width() <= 0 || area.height() <= 0 {
        return false;
    }
    if NEVER.load(Ordering::SeqCst) && there(app).is_none() {
        return on_wallpaper(app);
    }
    let started = Instant::now();
    let now = see(area, area, scale(app));
    said(&now, area, area, started);
    crate::glass::dock_read(now) && crate::tone::settle_dock_in_place(app, None)
}

/// What is behind a glass at `area`, read `from` there or from beside it.
fn see(area: Rect, from: Rect, scale: f64) -> Behind {
    let under = behind::solid(from);
    let seen = screen::pixels_in(from).map(|(bgra, width, height)| {
        let pixels = Small {
            bgra: &bgra,
            width,
            height,
        };
        Ground::seen(pixels, area, scale)
    });
    match (seen, under) {
        (Some(ground), under) => Behind::Seen(ground, under),
        // The screen could not be read. With a window there it could be
        // anything; with none it is the wallpaper.
        (None, Some(under)) => Behind::Unread(under),
        (None, None) => Behind::Wallpaper,
    }
}

/// How long it took, and nothing of what was read: that is never logged,
/// kept or written.
fn said(now: &Behind, area: Rect, from: Rect, started: Instant) {
    debug!(
        read = matches!(now, Behind::Seen(..)),
        window = now.under().is_some(),
        moved = (from.left - area.left) + (from.top - area.top),
        ms = started.elapsed().as_secs_f64() * 1000.0,
        "dock: read what is behind it before it comes in"
    );
}

fn scale(app: &AppHandle) -> f64 {
    app.get_webview_window(crate::dock::LABEL)
        .and_then(|window| window.hwnd().ok())
        .map_or(1.0, monitor::scale_for)
}

fn watch(app: &AppHandle) {
    let area = PLACE.get();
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
        // nobody.
        soon(app, changed);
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
    let now = there(app);
    let known = crate::glass::dock_under();
    let next = COMES.with_borrow_mut(|comes| comes.heard(known, now));
    if !matches!(next, Next::Nothing | Next::Follow(..)) {
        // The name over an icon took its look from what was there when it
        // came, and can't be read again while it covers it: it goes, and
        // the next one is right (KD-488).
        crate::flyout::hide_tooltip();
    }
    go_on(app, next);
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
        Next::Follow(token, after) => looks_after(app, token, after),
        Next::Colours(token, after) => {
            let started = Instant::now();
            let under = crate::glass::dock_under();
            if let Some(ground) =
                under.and_then(|under| shot(|shown, shot| seen_behind(shown, shot, under.1)))
            {
                crate::glass::dock_now(app, ground);
            }
            debug!(
                ms = started.elapsed().as_secs_f64() * 1000.0,
                "dock: read the colours behind its texts again"
            );
            looks_after(app, token, after);
        }
    }
}

/// In a moment: whether the user did anything there since.
fn looks_after(app: &AppHandle, token: u32, after: Duration) {
    #[cfg(feature = "bench")]
    if crate::bench::no_patches() {
        return;
    }
    // Over the bare desktop nothing is looked at again, whatever clear
    // gadget lies over it.
    if !crate::glass::window_behind() {
        COMES.with_borrow_mut(Comes::stop);
        return;
    }
    READ.set(READ.get().or_else(|| Some(Instant::now())));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(after).await;
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || looks(&handle, token));
    });
}

fn looks(app: &AppHandle, token: u32) {
    if WATCH.with_borrow(Option::is_none) {
        return;
    }
    if unseen() || !crate::dock::in_sight() {
        COMES.with_borrow_mut(Comes::stop);
        return;
    }
    let free = !behind::window_in_hand()
        && crate::glass::dock_made().is_none_or(|made| crate::dock::shown(made).is_some());
    let since = READ.get().map_or(Duration::MAX, |read| read.elapsed());
    let next = COMES.with_borrow_mut(|comes| comes.looks(token, free, behind::idle(), since));
    go_on(app, next);
}

/// A wait for a window that came is over.
fn rang(app: &AppHandle, token: u32) {
    if WATCH.with_borrow(Option::is_none) {
        return;
    }
    if unseen() || !crate::dock::in_sight() {
        // Not drawn yet, under a full-screen app or behind the lock screen:
        // it could stay so for hours, and whatever ends it asks for a read (`look_again`).
        COMES.with_borrow_mut(Comes::stop);
        return;
    }
    let now = there(app);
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
    let seen = shot(|shown, shot| {
        if crate::glass::only_wallpaper(shown, shot, under.1) {
            return Some(Behind::Clear(under));
        }
        let ground = seen_behind(shown, shot, under.1)?;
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

/// What is behind the dock that shows, over the window `under` it. That one
/// may end in the middle of the dock (KD-524): then Windows is asked what
/// lies past its end.
fn seen_behind(shown: &Shown, shot: Shot<'_>, under: Rect) -> Option<Ground> {
    let alone = shown
        .beyond(under)
        .is_none_or(|rest| behind::solid(rest).is_none());
    crate::glass::behind_shown(shown, shot, under, alone)
}

/// What `seen` makes of the dock and what the screen shows around it, for
/// what lies behind it to be read through its glass.
fn shot<T>(seen: impl FnOnce(&Shown, Shot<'_>) -> Option<T>) -> Option<T> {
    READ.set(Some(Instant::now()));
    let (shown, monitor) = crate::dock::shown(crate::glass::dock_made()?)?;
    let area = shown.place(monitor)?;
    let (bgra, ..) = screen::pixels_in(area)?;
    seen(&shown, Shot { bgra: &bgra, area })
}

/// Windows' blur just came behind the dock's glass (KD-661). On some PCs it
/// is black, with nothing said (KD-343): once it is all there, what shows
/// through the glass is held against the window as it was read before.
pub fn blur_came(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(BLUR_IS_THERE).await;
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if unseen() || !crate::dock::in_sight() || !crate::glass::dock_blurs() {
                return;
            }
            let under = crate::glass::dock_under();
            let now = under.and_then(|under| shot(|shown, shot| seen_behind(shown, shot, under.1)));
            if now.is_some_and(|now| crate::glass::dock_blur_is_black(&now)) {
                crate::popup_blur::dock_is_black(&handle);
            }
        });
    });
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
