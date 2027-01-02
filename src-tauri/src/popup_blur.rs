//! Whether Windows' blur behind the popups is one, or black (KD-343).
//!
//! `solid` asks once, at start, whether an adapter here can draw a blur. On
//! some PCs that answer is yes and the blur is black all the same, so a Light
//! menu is dark text on near-black. Only the screen can tell: once a popup is
//! at rest its cells are read again, off the UI thread, and held against what
//! `tone::look_behind` read there before it showed
//! (`kaleo_core::glass::blur`).
//!
//! Black: the glass is made anew, once, while the popup is on screen, and
//! looked at again. Still black: from then on the popups are drawn solid
//! (glass/guard at 100%) without the blur, those open too. The dock and the
//! widgets have no blur of Windows' behind them and stay glass.
//!
//! Settings and the license window have the blur behind windows of their own.
//! They are looked at the same way, each for itself, so they never end the
//! look at an open menu, and share the finding: one black blur found anywhere
//! turns them and the popups solid (KD-371).
//!
//! That is written down (`kaleo_core::glass::black`), so the next start is
//! solid from its first popup on, until the app, Windows or the graphics
//! driver is another one: then the blur is judged anew.
//!
//! Not where the blur was real before with the same Windows and driver
//! (KD-690): a laptop's went black after a night and was solid from then on,
//! for good. There the popups are solid for a while only. Then, and after
//! each sleep, all glass is made from scratch and the blur judged once more.
//!
//! Kaleo's Alt+Tab is held and let go sooner than that, and may be the first
//! popup there is (KD-398). So it is looked at right after it shows too, on
//! its glass beside the windows' pictures. Black at two looks in a row: it
//! turns solid at once, and that is written down as a doubt. While there is
//! one, it and the previews are solid from their first frame, until a menu,
//! a panel or a tooltip has shown that the blur is real, if after a new glass.
//!
//! Each popup is asked about until its blur is known to be real: Windows may
//! give a window that has the keyboard another picture than one that hasn't.
//! Nothing runs while no popup opens, and nothing read off the screen is kept
//! or logged.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use kaleo_core::appbar::Rect;
use kaleo_core::glass::black::{self, Here, Kept};
use kaleo_core::glass::blur::{Blur, beside, dark_around, judge, popup_fill, strips, window_fill};
use kaleo_core::tone::Linear;
use kaleo_core::win::{backdrop, monitor, popup, screen, theme, version};
use tauri::AppHandle;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::GlassLook;

/// The popups with Windows' blur behind them, by their name in
/// `tone::look_behind`.
const BLURRED: [&str; 5] = ["menu", "panel", "previews", "switcher", "tooltip"];
/// Everything that shows in the popups' window: a dragged icon too, which
/// has no blur.
const IN_WINDOW: [&str; 6] = [
    "menu",
    "panel",
    "previews",
    "switcher",
    "tooltip",
    "dragged icon",
];
const SWITCHER: &str = "switcher";
/// Those that are looked at. The previews show other apps' pictures and
/// little else, and a dark terminal is as good as the Dark fill over black.
/// Kaleo's Alt+Tab has pictures too, but enough glass beside them.
const JUDGED: [&str; 4] = ["menu", "panel", SWITCHER, "tooltip"];
/// Those that are solid while the blur is in doubt. The others show that it
/// is real, which takes their glass.
const SOLID_IN_DOUBT: [&str; 2] = ["previews", SWITCHER];
/// From the blur going on to the look at the screen: the page has drawn
/// (a first one within 400 ms) and faded in.
const AT_REST: Duration = Duration::from_millis(900);
const REST_TIMER: usize = 0x4B44_424C;
/// From the switcher showing to the first look at it, and from there to the
/// second: a few frames, for Windows to have drawn it.
const GLANCE: Duration = Duration::from_millis(50);
const GLANCE_TIMER: usize = 0x4B44_4247;

/// The blur stays black here: every popup is solid.
static STAYS_BLACK: AtomicBool = AtomicBool::new(false);
/// The popups' blur was black, now or at an earlier start, and hasn't been
/// seen to be real since.
static DOUBT: AtomicBool = AtomicBool::new(false);

/// The dock's own blur over windows was black (KD-661), in this run.
static DOCK_BLACK: AtomicBool = AtomicBool::new(false);

/// The blur was written down as real in this run.
static SAW_REAL: AtomicBool = AtomicBool::new(false);
/// The blur stays black, but was real here before: that it does isn't
/// written down, and it is looked at again.
static FOR_NOW: AtomicBool = AtomicBool::new(false);
/// How often it has been looked at again since the PC last woke.
static AGAIN: AtomicUsize = AtomicUsize::new(0);
/// How long the popups are solid before the next look. Each costs a dark
/// popup for a second or two where it is black still, so they are few.
const WAITS: [Duration; 3] = [
    Duration::from_mins(10),
    Duration::from_hours(1),
    Duration::from_hours(4),
];
/// After a sleep, once the graphics are up; and while something is open.
const SOON: Duration = Duration::from_secs(20);

/// The popups' window, which one popup has at a time.
const POPUPS: &str = "popups";
/// The windows with Windows' blur behind them for themselves. One black blur
/// found, theirs or a popup's, settles it for all (KD-371).
pub const SETTINGS: &str = "settings";
pub const LICENSE: &str = "license";

fn in_popups(what: &str) -> bool {
    IN_WINDOW.contains(&what)
}

/// Where `what` shows, if that is looked at: what opens in one place ends
/// the look at what was there before it, and at nothing else (KD-368).
fn place(what: &str) -> Option<&'static str> {
    if in_popups(what) {
        return Some(POPUPS);
    }
    [SETTINGS, LICENSE].into_iter().find(|own| *own == what)
}

/// What was behind the popup, or the window, that is opening.
#[derive(Clone)]
struct Behind {
    /// Tells it from the next one.
    seq: u32,
    what: &'static str,
    place: &'static str,
    /// Its window, once its blur is on.
    window: isize,
    area: Rect,
    cell: u32,
    cells: Vec<Linear>,
    /// What it is drawn in.
    fill: [u8; 4],
    /// Where it shows other windows, on the screen.
    pictures: Vec<Rect>,
    /// It was black at the first look right after it showed.
    was_black: bool,
}

thread_local! {
    /// At most one for each place.
    static BEHIND: RefCell<Vec<Behind>> = const { RefCell::new(Vec::new()) };
    static SEQ: Cell<u32> = const { Cell::new(0) };
    /// The look of the popup that is open.
    static LOOK: Cell<Option<GlassLook>> = const { Cell::new(None) };
    /// Those whose blur is known to be real.
    static REAL: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// The places whose glass was black and has been made anew.
    static RENEWED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Whether an earlier start found the blur black for good. Before the first
/// popup.
pub fn start() {
    // Screenshots without the blur: none to be black.
    if crate::dock::blur_off_asked() {
        return;
    }
    let dir = taskbar_guard::paths::data_dir();
    match black::kept(&dir, here) {
        Kept::Nothing => DOUBT.store(black::doubted(&dir), Ordering::SeqCst),
        Kept::Black => {
            STAYS_BLACK.store(true, Ordering::SeqCst);
            info!("popups: blur stayed black at an earlier start so popups are solid");
        }
        Kept::Outdated => {
            info!(
                "popups: blur stayed black with another version of the app, Windows or the graphics driver, so it is judged anew"
            );
            doubt();
            if let Err(err) = black::forget(&dir) {
                warn!(%err, "popups: the old finding on the blur stays");
            }
        }
    }
    if in_doubt() {
        info!("popups: blur was black here before so Alt+Tab and the previews start solid");
    }
}

fn in_doubt() -> bool {
    DOUBT.load(Ordering::SeqCst)
}

/// Whether the dock may have the blur behind its glass over a window
/// (KD-661): where nothing has shown it to be black. Windows 10's is another
/// one, which follows the whole window.
pub fn for_the_dock() -> bool {
    #[cfg(feature = "bench")]
    if crate::bench::glass_anyway() {
        return false;
    }
    !stays_black()
        && !in_doubt()
        && !DOCK_BLACK.load(Ordering::SeqCst)
        && !crate::dock::blur_off_asked()
        && version::has_host_backdrop()
}

/// The dock's blur came out black: the dock has the glass that needs none
/// from here on. Main thread, and not within the dock's own work.
pub fn dock_is_black(app: &AppHandle) {
    if !DOCK_BLACK.swap(true, Ordering::SeqCst) {
        warn!("popups: blur is black behind the dock, so it does without");
        crate::tone::settle_dock(app, None);
    }
}

/// The dock does without the blur too, or has it again.
fn dock_looks_again() {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || crate::tone::settle_dock(&handle, None));
    });
}

/// The blur was black: known at the next start too.
fn doubt() {
    DOUBT.store(true, Ordering::SeqCst);
    dock_looks_again();
    drop(tauri::async_runtime::spawn_blocking(|| {
        if let Err(err) = black::doubt(&taskbar_guard::paths::data_dir()) {
            warn!(%err, "popups: the next start won't know that the blur was black");
        }
    }));
}

/// The blur is real: the next start needs no doubt.
fn trust() {
    drop(tauri::async_runtime::spawn_blocking(|| {
        // Black again before this ran: that doubt stays.
        if in_doubt() {
            return;
        }
        if let Err(err) = black::trust(&taskbar_guard::paths::data_dir()) {
            warn!(%err, "popups: the doubt about the blur stays for the next start");
        }
    }));
}

/// The blur is real with this Windows and driver: a black one later isn't
/// for good. Once a run, as asking for the driver costs a little.
fn saw_real() {
    if SAW_REAL.swap(true, Ordering::SeqCst) {
        return;
    }
    drop(tauri::async_runtime::spawn_blocking(|| {
        if let Err(err) = black::saw_real(&taskbar_guard::paths::data_dir(), &here()) {
            warn!(%err, "popups: that the blur is real here is not written down");
        }
    }));
}

/// The PC woke: a blur that is black for now is looked at again.
pub fn woke() {
    if stays_black() && FOR_NOW.load(Ordering::SeqCst) {
        AGAIN.store(0, Ordering::SeqCst);
        look_again_in(SOON);
    }
}

fn look_again_in(wait: Duration) {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || look_again(&handle));
    });
}

/// The popups have their glass again, made from scratch, and the next menu,
/// panel or tooltip shows whether its blur is real. Main thread.
fn look_again(app: &AppHandle) {
    if !stays_black() || !FOR_NOW.load(Ordering::SeqCst) {
        return;
    }
    let shows = |label: &str| {
        let window = tauri::Manager::get_webview_window(app, label);
        window.is_some_and(|window| window.is_visible().unwrap_or(true))
    };
    if LOOK.get().is_some() || shows(SETTINGS) || shows(LICENSE) {
        look_again_in(SOON);
        return;
    }
    info!("popups: the blur was real here before, so it is looked at again");
    FOR_NOW.store(false, Ordering::SeqCst);
    STAYS_BLACK.store(false, Ordering::SeqCst);
    REAL.with_borrow_mut(Vec::clear);
    RENEWED.with_borrow_mut(Vec::clear);
    backdrop::start_over();
    crate::popups::glass_gone();
    crate::ipc::solid_changed(app, crate::solid::now());
}

/// What the finding holds for.
fn here() -> Here {
    Here {
        app: format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            crate::settings_window::commit()
        ),
        windows: version::name(),
        graphics: theme::graphics(),
    }
}

/// Whether the popups are solid because the blur behind them stays black.
pub fn stays_black() -> bool {
    STAYS_BLACK.load(Ordering::SeqCst)
}

/// The look of the popup `what`: solid where the blur stays black, or may be
/// black and `what` would be read before it is known.
pub fn look(what: &str, look: GlassLook) -> GlassLook {
    if is_solid(what, stays_black(), in_doubt()) {
        return GlassLook { guard: 100, ..look };
    }
    look
}

fn is_solid(what: &str, stays_black: bool, in_doubt: bool) -> bool {
    (stays_black && BLURRED.contains(&what)) || (in_doubt && SOLID_IN_DOUBT.contains(&what))
}

/// The popup `what` is about to show over `cells`, the screen in `area` in
/// cells of `cell` pixels. Main thread.
///
/// Only what takes the popups' window ends the look at the one before it.
/// The Island, a toast and Settings have windows of their own and read the
/// screen while a menu is open (the Island about once a second): they change
/// nothing here, or hardly a menu would ever be looked at (KD-368).
pub fn behind(what: &'static str, area: Rect, cell: u32, cells: Vec<Linear>, look: GlassLook) {
    let Some(place) = place(what) else {
        return;
    };
    let popup = place == POPUPS;
    if popup {
        LOOK.set(Some(look));
    }
    let known = (popup && !JUDGED.contains(&what))
        || is_solid(what, stays_black(), in_doubt())
        || REAL.with_borrow(|real| is_real(what, real));
    let seq = SEQ.get().wrapping_add(1);
    SEQ.set(seq);
    drop_place(place);
    if known || cells.is_empty() {
        return;
    }
    let fill = if popup {
        popup_fill(crate::glass::settings().style, look.dark, look.guard)
    } else {
        window_fill(look.dark)
    };
    BEHIND.with_borrow_mut(|open| {
        open.push(Behind {
            seq,
            what,
            place,
            window: 0,
            area,
            cell,
            cells,
            fill,
            pictures: Vec::new(),
            was_black: false,
        });
    });
}

/// Whether `what` has a real blur, going by the `real` ones. Neither the
/// tooltip nor the switcher takes the keyboard, so what goes for one goes
/// for the other.
fn is_real(what: &str, real: &[&str]) -> bool {
    real.contains(&what) || (what == SWITCHER && real.contains(&"tooltip"))
}

/// The license window is about to show in `area`: what is there now is
/// read, unless there is nothing to find out. Its tone is Windows' own.
/// Main thread.
pub fn behind_license(area: Rect, scale: f64) {
    let known = stays_black() || REAL.with_borrow(|real| real.contains(&LICENSE));
    if known || crate::dock::blur_off_asked() || crate::solid::wanted() {
        return;
    }
    let cell = crate::tone::cell(scale);
    let look = GlassLook {
        dark: theme::apps_use_dark(),
        guard: 0,
        help: 0,
    };
    behind(LICENSE, area, cell, screen::cells_in(area, cell), look);
}

/// What was read behind the window `own` is old, or it is drawn in another
/// tone by now: its blur is not judged by that. Main thread.
pub fn outdated(own: &'static str) {
    drop_place(own);
}

fn drop_place(place: &str) {
    BEHIND.with_borrow_mut(|open| open.retain(|was| was.place != place));
}

/// Windows' blur is on behind the popup in `hwnd`: looked at once it is at
/// rest, if it isn't known yet. Main thread.
pub fn ask(app: &AppHandle, hwnd: HWND) {
    ask_in(app, hwnd, POPUPS);
}

/// The same for Settings and the license window (`own`), which show with
/// the blur on.
pub fn ask_window(app: &AppHandle, hwnd: HWND, own: &'static str) {
    ask_in(app, hwnd, own);
}

fn ask_in(app: &AppHandle, hwnd: HWND, place: &str) {
    // Screenshots without the blur: there is nothing to look at.
    if crate::dock::blur_off_asked() {
        return;
    }
    let open = BEHIND.with_borrow_mut(|open| {
        let was = open.iter_mut().find(|was| was.place == place);
        was.map(|was| was.window = hwnd.0 as isize).is_some()
    });
    if open {
        let _ = APP.set(app.clone());
        popup::run_after(hwnd, REST_TIMER, AT_REST, Some(at_rest));
    }
}

static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

/// The switcher in `hwnd` shows other windows at `pictures`, on the screen.
/// `first`: it just came on screen, so it is looked at now, not only at
/// rest. Nothing to do once its blur is known. Main thread.
pub fn shows(hwnd: HWND, pictures: impl FnOnce() -> Vec<Rect>, first: bool) {
    let open = BEHIND.with_borrow_mut(|open| {
        let was = open.iter_mut().find(|was| was.window == hwnd.0 as isize);
        was.map(|was| was.pictures = pictures()).is_some()
    });
    if open && first {
        popup::run_after(hwnd, GLANCE_TIMER, GLANCE, Some(at_a_glance));
    }
}

/// The blur behind the popup went off. Main thread.
pub fn wait(hwnd: HWND) {
    popup::stop_soon(hwnd, REST_TIMER);
    popup::stop_soon(hwnd, GLANCE_TIMER);
}

/// The popup went. Main thread.
pub fn forget(hwnd: HWND) {
    wait(hwnd);
    LOOK.set(None);
    drop_place(POPUPS);
}

unsafe extern "system" fn at_rest(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    look_at(hwnd, judged);
}

unsafe extern "system" fn at_a_glance(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    look_at(hwnd, glanced);
}

/// Reads the screen where what is open in `hwnd` lies, off this thread, and
/// hands `then` its number, where its card was and the verdict.
fn look_at(hwnd: HWND, then: fn(u32, Rect, Blur)) {
    let was = BEHIND.with_borrow(|open| {
        let mut open = open.iter();
        open.find(|was| was.window == hwnd.0 as isize).cloned()
    });
    let Some(was) = was else {
        return;
    };
    // Other windows can lie over one that isn't a popup: then it is their
    // colours that would be read.
    let covered = was.place != POPUPS && !popup::is_front(hwnd);
    if covered || crate::solid::is_solid() {
        debug!(
            what = was.what,
            covered, "popups: its blur is not looked at"
        );
        if covered {
            drop_place(was.place);
        }
        return;
    }
    let (Some(app), Some(card)) = (APP.get(), popup::card(hwnd)) else {
        return;
    };
    drop(tauri::async_runtime::spawn_blocking(move || {
        let now = screen::cells_in(was.area, was.cell);
        let cell = i32::try_from(was.cell).unwrap_or(0);
        // Behind the card it may be black by now, as around it.
        let around: Vec<Linear> = monitor::bounds(card)
            .map(|(monitor, _)| strips(card, 2 * cell, monitor))
            .unwrap_or_default()
            .into_iter()
            .flat_map(|strip| screen::cells_in(strip, was.cell))
            .collect();
        let verdict = match judge(
            was.fill,
            &beside(was.area, cell, card, &was.pictures, &was.cells, &now),
        ) {
            Blur::Black if dark_around(was.fill, &around) => Blur::Unsure,
            verdict => verdict,
        };
        let seq = was.seq;
        let told = app.run_on_main_thread(move || then(seq, card, verdict));
        if let Err(err) = told {
            warn!(%err, "popups: what the blur is was not told");
        }
    }));
}

/// The verdict on the switcher, opened as `seq`, right after it showed, read
/// while its card was at `card`. Only black counts: not drawn yet, it would
/// look as if all of the page showed through.
fn glanced(seq: u32, card: Rect, verdict: Blur) {
    if verdict != Blur::Black {
        return;
    }
    let was = BEHIND.with_borrow_mut(|open| {
        let was = open.iter_mut().find(|was| was.seq == seq)?;
        let again = std::mem::replace(&mut was.was_black, true);
        Some((HWND(was.window as *mut _), again))
    });
    let Some((hwnd, again)) = was else {
        return;
    };
    if popup::card(hwnd) != Some(card) || crate::solid::is_solid() {
        // Its next look is the one at rest.
        return;
    }
    if again {
        doubtful(hwnd);
    } else {
        popup::run_after(hwnd, GLANCE_TIMER, GLANCE, Some(at_a_glance));
    }
}

/// The switcher in `hwnd` is on a black blur: it turns solid where it is. A
/// menu, a panel or a tooltip finds out whether a new glass helps.
fn doubtful(hwnd: HWND) {
    warn!("popups: blur is black behind Alt+Tab so it turns solid");
    doubt();
    // What was real before is looked at again, or nothing would end the doubt.
    REAL.with_borrow_mut(|real| real.retain(|it| !in_popups(it)));
    wait(hwnd);
    drop_place(POPUPS);
    if let Some(look) = LOOK.get() {
        crate::switcher::retone(GlassLook { guard: 100, ..look });
    }
}

/// The verdict on what opened as `seq`, read while its card was at `card`.
fn judged(seq: u32, card: Rect, verdict: Blur) {
    let was = BEHIND.with_borrow(|open| {
        let mut open = open.iter();
        let was = open.find(|was| was.seq == seq)?;
        Some((was.what, was.place, was.window))
    });
    // It closed meanwhile.
    let Some((what, place, window)) = was else {
        debug!("popups: gone before its blur was settled, the next one is looked at");
        return;
    };
    let hwnd = HWND(window as *mut _);
    // It moved, or another window came over it: what was read may not have
    // been it.
    let moved = popup::card(hwnd) != Some(card);
    let covered = place != POPUPS && !popup::is_front(hwnd);
    let solid = crate::solid::is_solid();
    // What was behind a window that stays open is soon old: one look, and
    // another only at the glass made anew.
    let anew = verdict == Blur::Black && !RENEWED.with_borrow(|done| done.contains(&place));
    if place != POPUPS && (moved || covered || solid || !anew) {
        drop_place(place);
    }
    if moved || covered || solid {
        debug!(
            what,
            moved,
            covered,
            solid,
            "popups: what its blur is wasn't settled, the next one is looked at"
        );
        return;
    }
    match verdict {
        Blur::Unsure => debug!(what, "popups: can't tell whether the blur is real here"),
        Blur::Real => {
            REAL.with_borrow_mut(|real| real.push(what));
            drop_place(place);
            saw_real();
            if place == POPUPS {
                if DOUBT.swap(false, Ordering::SeqCst) {
                    dock_looks_again();
                }
                // With a new glass, the next start begins black again.
                if RENEWED.with_borrow(Vec::is_empty) {
                    trust();
                }
            }
            if RENEWED.with_borrow(|done| done.contains(&place)) {
                info!(what, "popups: blur was black and is real after a new glass");
            } else {
                info!(what, "popups: blur is real");
            }
        }
        Blur::Black if what == SWITCHER => doubtful(hwnd),
        Blur::Black if anew => {
            // A window's says nothing against popups seen to be real.
            if place == POPUPS || REAL.with_borrow(|real| !real.iter().any(|it| in_popups(it))) {
                doubt();
            }
            RENEWED.with_borrow_mut(|done| done.push(place));
            warn!(what, "popups: blur is black, so its glass is made anew");
            if !popup::renew_blur(hwnd) {
                warn!("popups: Windows refused a new glass");
            }
            popup::run_after(hwnd, REST_TIMER, AT_REST, Some(at_rest));
        }
        Blur::Black => {
            warn!(what, "popups: blur stays black so popups are solid");
            settled();
        }
    }
}

/// The blur stays black, wherever that was found: every popup and window
/// that has it is solid from now on, those open too.
fn settled() {
    STAYS_BLACK.store(true, Ordering::SeqCst);
    dock_looks_again();
    drop(tauri::async_runtime::spawn_blocking(|| {
        let dir = taskbar_guard::paths::data_dir();
        let here = here();
        if black::was_real(&dir, &here) {
            FOR_NOW.store(true, Ordering::SeqCst);
            let wait = WAITS.get(AGAIN.fetch_add(1, Ordering::SeqCst));
            info!(
                ?wait,
                "popups: the blur was real here before, so they are solid for now"
            );
            if let Some(&wait) = wait {
                look_again_in(wait);
            }
        } else if let Err(err) = black::keep(&dir, &here) {
            warn!(%err, "popups: the next start has to find out again that the blur is black");
        }
    }));
    BEHIND.with_borrow_mut(Vec::clear);
    crate::popups::effects_changed();
    // Settings and the license window: over black their glass is grey.
    if let Some(app) = APP.get() {
        crate::ipc::solid_changed(app, crate::solid::now());
    }
    if let Some(look) = LOOK.get() {
        let look = GlassLook { guard: 100, ..look };
        crate::menu::retone(look);
        crate::panel::retone(look);
        crate::preview::retone(look);
        crate::flyout::retone(look);
        crate::switcher::retone(look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opens(what: &'static str) {
        let area = Rect {
            left: 0,
            top: 0,
            right: 32,
            bottom: 32,
        };
        let look = GlassLook {
            dark: false,
            guard: 0,
            help: 0,
        };
        behind(what, area, 16, vec![Linear([1.0; 3]); 4], look);
    }

    fn looked_at() -> Vec<&'static str> {
        BEHIND.with_borrow(|open| open.iter().map(|was| was.what).collect())
    }

    /// The Island picks its tone about once a second. That once dropped the
    /// menu the look was for, so a black blur was never found (KD-368).
    #[test]
    fn only_the_popups_window_ends_the_look_at_an_open_menu() {
        opens("menu");
        for other in ["island", "toast"] {
            opens(other);
            assert_eq!(looked_at(), ["menu"], "{other}");
        }
        // These take the popups' window from the menu.
        opens("panel");
        assert_eq!(looked_at(), ["panel"]);
        for other in ["previews", "dragged icon"] {
            opens("tooltip");
            assert_eq!(looked_at(), ["tooltip"]);
            opens(other);
            assert!(looked_at().is_empty(), "{other}");
        }
        opens("tooltip");
        opens(SWITCHER);
        assert_eq!(looked_at(), [SWITCHER]);
    }

    /// KD-398: a menu keeps its glass while the blur is in doubt, or it could
    /// never show that it is real.
    #[test]
    fn in_doubt_only_those_that_cant_be_judged_first_are_solid() {
        for what in IN_WINDOW {
            let unread = ["previews", SWITCHER].contains(&what);
            assert_eq!(is_solid(what, false, true), unread, "{what}");
            assert!(!is_solid(what, false, false), "{what}");
            assert_eq!(is_solid(what, true, false), what != "dragged icon");
        }
    }

    #[test]
    fn a_menus_real_blur_doesnt_answer_for_the_switcher() {
        assert!(!is_real(SWITCHER, &["menu", "panel", SETTINGS]));
        assert!(is_real(SWITCHER, &["tooltip"]));
        assert!(is_real(SWITCHER, &[SWITCHER]));
        assert!(!is_real("tooltip", &[SWITCHER]));
    }

    #[test]
    fn settings_and_the_license_window_are_looked_at_beside_a_menu() {
        opens("menu");
        opens(SETTINGS);
        opens(LICENSE);
        assert_eq!(looked_at(), ["menu", SETTINGS, LICENSE]);
        // A menu over Settings, then Settings opened anew.
        opens("tooltip");
        assert_eq!(looked_at(), [SETTINGS, LICENSE, "tooltip"]);
        opens(SETTINGS);
        assert_eq!(looked_at(), [LICENSE, "tooltip", SETTINGS]);
    }

    #[test]
    fn each_is_held_against_what_it_is_drawn_in() {
        opens(SETTINGS);
        opens("menu");
        let fills = BEHIND.with_borrow(|open| open.iter().map(|was| was.fill).collect::<Vec<_>>());
        assert_eq!(fills[0], window_fill(false));
        assert_ne!(fills[1], fills[0]);
    }
}
