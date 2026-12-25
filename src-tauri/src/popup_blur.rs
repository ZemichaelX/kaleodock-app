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
//! That is written down (`kaleo_core::glass::black`), so the next start is
//! solid from its first popup on, until the app, Windows or the graphics
//! driver is another one: then the blur is judged anew.
//!
//! Each popup is asked about until its blur is known to be real: Windows may
//! give a window that has the keyboard another picture than one that hasn't.
//! Nothing runs while no popup opens, and nothing read off the screen is kept
//! or logged.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kaleo_core::appbar::Rect;
use kaleo_core::glass::black::{self, Here, Kept};
use kaleo_core::glass::blur::{Blur, dark_around, judge, popup_fill, strips, within};
use kaleo_core::tone::Linear;
use kaleo_core::win::{monitor, popup, screen, theme, version};
use tauri::AppHandle;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::GlassLook;

/// The popups with Windows' blur behind them, by their name in
/// `tone::look_behind`.
const BLURRED: [&str; 4] = ["menu", "panel", "previews", "tooltip"];
/// Everything that shows in the popups' window: a dragged icon too, which
/// has no blur.
const IN_WINDOW: [&str; 5] = ["menu", "panel", "previews", "tooltip", "dragged icon"];
/// Those that are looked at. The previews show other apps' pictures, where a
/// dark terminal is as good as the Dark fill over black; so does Kaleo's
/// Alt+Tab, which reads nothing behind it.
const JUDGED: [&str; 3] = ["menu", "panel", "tooltip"];
/// From the blur going on to the look at the screen: the page has drawn
/// (a first one within 400 ms) and faded in.
const AT_REST: Duration = Duration::from_millis(900);
const REST_TIMER: usize = 0x4B44_424C;

/// The blur stays black here: every popup is solid.
static STAYS_BLACK: AtomicBool = AtomicBool::new(false);

/// What was behind the popup that is opening.
#[derive(Clone)]
struct Behind {
    /// Tells it from the next one.
    seq: u32,
    what: &'static str,
    area: Rect,
    cell: u32,
    cells: Vec<Linear>,
    look: GlassLook,
}

thread_local! {
    static BEHIND: RefCell<Option<Behind>> = const { RefCell::new(None) };
    static SEQ: Cell<u32> = const { Cell::new(0) };
    /// The popups whose blur is known to be real.
    static REAL: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// The glass was black and has been made anew.
    static RENEWED: Cell<bool> = const { Cell::new(false) };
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
        Kept::Nothing => {}
        Kept::Black => {
            STAYS_BLACK.store(true, Ordering::SeqCst);
            info!("popups: blur stayed black at an earlier start so popups are solid");
        }
        Kept::Outdated => {
            info!(
                "popups: blur stayed black with another version of the app, Windows or the graphics driver, so it is judged anew"
            );
            if let Err(err) = black::forget(&dir) {
                warn!(%err, "popups: the old finding on the blur stays");
            }
        }
    }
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

/// The look of the popup `what`: solid where the blur stays black.
pub fn look(what: &str, look: GlassLook) -> GlassLook {
    if stays_black() && BLURRED.contains(&what) {
        return GlassLook { guard: 100, ..look };
    }
    look
}

/// The popup `what` is about to show over `cells`, the screen in `area` in
/// cells of `cell` pixels. Main thread.
///
/// Only what takes the popups' window ends the look at the one before it.
/// The Island, a toast and Settings have windows of their own and read the
/// screen while a menu is open (the Island about once a second): they change
/// nothing here, or hardly a menu would ever be looked at (KD-368).
pub fn behind(what: &'static str, area: Rect, cell: u32, cells: Vec<Linear>, look: GlassLook) {
    if !IN_WINDOW.contains(&what) {
        return;
    }
    let known =
        !JUDGED.contains(&what) || stays_black() || REAL.with_borrow(|real| real.contains(&what));
    let seq = SEQ.get().wrapping_add(1);
    SEQ.set(seq);
    BEHIND.set((!known && !cells.is_empty()).then_some(Behind {
        seq,
        what,
        area,
        cell,
        cells,
        look,
    }));
}

/// Windows' blur is on behind the popup in `hwnd`: looked at once it is at
/// rest, if it isn't known yet. Main thread.
pub fn ask(app: &AppHandle, hwnd: HWND) {
    // Screenshots without the blur: there is nothing to look at.
    if crate::dock::blur_off_asked() || BEHIND.with_borrow(Option::is_none) {
        return;
    }
    let _ = APP.set(app.clone());
    popup::run_after(hwnd, REST_TIMER, AT_REST, Some(at_rest));
}

static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

/// The blur behind the popup went off. Main thread.
pub fn wait(hwnd: HWND) {
    popup::stop_soon(hwnd, REST_TIMER);
}

/// The popup went. Main thread.
pub fn forget(hwnd: HWND) {
    wait(hwnd);
    BEHIND.set(None);
}

unsafe extern "system" fn at_rest(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    if crate::solid::is_solid() {
        return;
    }
    let (Some(app), Some(card), Some(was)) = (
        APP.get(),
        popup::card(hwnd),
        BEHIND.with_borrow(Clone::clone),
    ) else {
        return;
    };
    let style = crate::glass::settings().style;
    let fill = popup_fill(style, was.look.dark, was.look.guard);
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
        let verdict = match judge(fill, &within(was.area, cell, card, &was.cells, &now)) {
            Blur::Black if dark_around(fill, &around) => Blur::Unsure,
            verdict => verdict,
        };
        let (seq, what) = (was.seq, was.what);
        let told = app.run_on_main_thread(move || judged(seq, what, card, verdict));
        if let Err(err) = told {
            warn!(%err, "popups: what the blur is was not told");
        }
    }));
}

/// The verdict on popup `seq`, read while its card was at `card`.
fn judged(seq: u32, what: &'static str, card: Rect, verdict: Blur) {
    let Some(hwnd) = crate::popups::window() else {
        return;
    };
    let same = BEHIND.with_borrow(|was| was.as_ref().is_some_and(|was| was.seq == seq));
    // It closed or moved meanwhile: what was read may not have been it.
    let moved = popup::card(hwnd) != Some(card);
    let solid = crate::solid::is_solid();
    if !same || moved || solid {
        debug!(
            what,
            same,
            moved,
            solid,
            "popups: what its blur is wasn't settled, the next one is looked at"
        );
        return;
    }
    match verdict {
        Blur::Unsure => debug!(what, "popups: can't tell whether the blur is real here"),
        Blur::Real => {
            REAL.with_borrow_mut(|real| real.push(what));
            BEHIND.set(None);
            if RENEWED.get() {
                info!(what, "popups: blur was black and is real after a new glass");
            } else {
                info!(what, "popups: blur is real");
            }
        }
        Blur::Black if !RENEWED.get() => {
            RENEWED.set(true);
            warn!(what, "popups: blur is black, so its glass is made anew");
            if !popup::renew_blur(hwnd) {
                warn!("popups: Windows refused a new glass");
            }
            popup::run_after(hwnd, REST_TIMER, AT_REST, Some(at_rest));
        }
        Blur::Black => {
            warn!(what, "popups: blur stays black so popups are solid");
            STAYS_BLACK.store(true, Ordering::SeqCst);
            drop(tauri::async_runtime::spawn_blocking(|| {
                if let Err(err) = black::keep(&taskbar_guard::paths::data_dir(), &here()) {
                    warn!(%err, "popups: the next start has to find out again that the blur is black");
                }
            }));
            let look = BEHIND.with_borrow_mut(Option::take).map(|was| was.look);
            crate::popups::effects_changed();
            // Settings and the license window have the same blur behind
            // them: over black their glass is grey (KD-371).
            if let Some(app) = APP.get() {
                crate::ipc::solid_changed(app, crate::solid::now());
            }
            if let Some(look) = look {
                let look = GlassLook { guard: 100, ..look };
                crate::menu::retone(look);
                crate::panel::retone(look);
                crate::preview::retone(look);
                crate::flyout::retone(look);
            }
        }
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
        };
        behind(what, area, 16, vec![Linear([1.0; 3]); 4], look);
    }

    fn looked_at() -> Option<&'static str> {
        BEHIND.with_borrow(|was| was.as_ref().map(|was| was.what))
    }

    /// The Island picks its tone about once a second. That once dropped the
    /// menu the look was for, so a black blur was never found (KD-368).
    #[test]
    fn a_window_of_its_own_never_ends_the_look_at_an_open_menu() {
        opens("menu");
        for other in ["island", "toast", "settings"] {
            opens(other);
            assert_eq!(looked_at(), Some("menu"), "{other}");
        }
        // These take the popups' window from the menu.
        opens("panel");
        assert_eq!(looked_at(), Some("panel"));
        for other in ["previews", "dragged icon"] {
            opens("tooltip");
            assert_eq!(looked_at(), Some("tooltip"));
            opens(other);
            assert_eq!(looked_at(), None, "{other}");
        }
    }
}
