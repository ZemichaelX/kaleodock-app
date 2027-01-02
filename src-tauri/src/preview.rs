//! Window previews: rest the pointer on an app with open windows and a glass
//! card shows each window's title and a live thumbnail.
//!
//! The card is drawn in the popups' shared web view (`popups`), made a
//! second after the dock is on screen so it never delays start-up, and
//! kept hidden until used. Previews don't open while a menu is open. The thumbnails are not pictures: DWM draws the windows live into
//! the card at rectangles the core works out (`kaleo_core::preview`). The
//! UI draws the glass, titles and buttons around them.
//!
//! A layout is shown in two steps so the thumbnails never appear on bare
//! glass: the window shows (still empty, so nothing is seen), the core
//! sends the layout, the UI paints it and answers `preview_drawn`, and only
//! then do the thumbnails go on. A hidden web view does not paint, which is
//! why the window shows first. If the answer never comes the thumbnails go
//! on anyway a moment later.
//!
//! Peek: resting on a tile for [`PEEK_DELAY`] shows that window full size
//! where it is, with the other windows faded over the wallpaper
//! (`kaleo_core::win::peek`). The page says
//! which tile the pointer is on; a one-shot timer on the window waits, so
//! nothing polls. Moving to another tile peeks that one at once; leaving
//! the tiles, a click, Esc, the previews closing (a menu opening among
//! them) and the dock's exit end it. Peek's windows exist only while it is
//! on. A window that closes meanwhile drops out of Peek at once.
//!
//! Everything here runs on the main thread, where the window lives.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::appbar::Rect;
use kaleo_core::flyout::{early_click, early_click_stands};
use kaleo_core::peek::PEEK_DELAY;
use kaleo_core::preview::{PreviewLayout, layout, scrolled, wheel_tiles};
use kaleo_core::win::apps::hwnd_of;
use kaleo_core::win::peek::Peek;
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use kaleo_core::win::thumbnail::Thumbnail;
use kaleo_core::win::wheel::WheelHook;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{
    APPS, DockWindowInfo, GlassLook, PreviewChanged, PreviewTile, PxRect, WindowPreview,
};
use crate::popups::{self, Role};

/// After the dock is on screen, so start-up never waits for this.
const CREATE_AFTER: Duration = Duration::from_secs(1);
/// Leaving an app closes its previews this much later, so the pointer can
/// travel from the app to them (or to the next app) without a flicker.
const HIDE_AFTER: Duration = Duration::from_millis(250);
/// The card's corner radius (`--kd-radius-dock-tile`), in DIPs.
const CARD_RADIUS: f64 = 20.0;
/// The longest the thumbnails wait for the UI to paint a layout.
const DRAWN_WITHIN: Duration = Duration::from_millis(200);

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of the layout on screen, for `current` to read from any thread:
/// commands run on the main thread, which must not wait on itself.
static SHOWN: Mutex<Option<WindowPreview>> = Mutex::new(None);
/// Peek is on, for the apps thread to read: only then does a closed
/// window need the main thread.
static PEEKING: AtomicBool = AtomicBool::new(false);

struct Previews {
    hwnd: HWND,
    /// The app shown and its slot in the dock window, to lay out
    /// again when its windows change.
    shown: Option<(String, PxRect)>,
    /// The first tile in view, when there are more than fit.
    first: usize,
    /// What is on screen, or about to be once the UI has painted it.
    preview: Option<WindowPreview>,
    /// Thumbnails by source window, and where each goes (client pixels).
    thumbs: Vec<(u64, Thumbnail, Rect, bool)>,
    visible: bool,
    /// Where the card is on screen, while it is.
    card: Option<Rect>,
    /// Takes wheel turns over the card while it is on screen.
    wheel: Option<WheelHook>,
    /// A wheel turn short of a notch, kept for the next.
    wheel_carry: i32,
    /// The layout whose thumbnails are on.
    revealed: Option<u32>,
    hovered: bool,
    /// The pointer was last seen off the dock and off the card.
    away: bool,
    /// Where the pointer was when the card was laid out again from under
    /// it (a closed window's tile gone, the card shrinking): the card
    /// moved, not the pointer, so that alone never closes it. The first
    /// real move off it does ([`on_move`]).
    still_at: Option<(i32, i32)>,
    /// Bumped by everything that shows or hides, so a late "hide" from an
    /// earlier departure does nothing.
    token: u64,
    seq: u32,
    /// Read from what is behind the card as it appears, and kept while it
    /// is on screen: read again then, it would read the card.
    look: GlassLook,
    shadow: SurfaceShadow,
    /// The window Peek shows (its id, as the tiles have it), while on.
    peek: Option<(String, Peek)>,
    /// The tile the pointer rests on, until [`PEEK_DELAY`] is up.
    peek_due: Option<String>,
}

/// A window's size in pixels, or `None` when Windows has no picture of it
/// (it is minimised).
type Source = Option<(i32, i32)>;

/// The app whose previews were asked for before they could open.
struct Early {
    key: String,
    /// Its slot in the dock window.
    anchor: PxRect,
    at: Instant,
    /// By a click on it, not by a rest of the pointer: a second click on it
    /// takes the first back.
    clicked: bool,
}

thread_local! {
    static PREVIEWS: RefCell<Option<Previews>> = const { RefCell::new(None) };
    /// The last rest or click on an app from before the popups' window was
    /// there: its previews open once their page has loaded
    /// ([`page_loaded`]). What closes previews drops it.
    static EARLY: RefCell<Option<Early>> = const { RefCell::new(None) };
}

/// The popups' window is there, so previews can open. Main thread.
fn ready() -> bool {
    PREVIEWS.with(|cell| {
        cell.try_borrow()
            .map_or(true, |previews| previews.is_some())
    })
}

fn forget_early() {
    EARLY.with(|early| early.borrow_mut().take());
}

fn with_previews(f: impl FnOnce(&mut Previews)) {
    PREVIEWS.with(|cell| {
        if let Ok(mut previews) = cell.try_borrow_mut()
            && let Some(previews) = previews.as_mut()
        {
            f(previews);
        }
    });
}

fn on_main(f: impl FnOnce(&mut Previews) + Send + 'static) {
    if let Some(app) = APP.get() {
        let _ = app.run_on_main_thread(move || with_previews(f));
    }
}

/// As [`on_main`], for what closes the previews: what was asked for before
/// they could open goes too.
fn on_main_closing(f: impl FnOnce(&mut Previews) + Send + 'static) {
    if let Some(app) = APP.get() {
        let _ = app.run_on_main_thread(move || {
            forget_early();
            with_previews(f);
        });
    }
}

/// From now on the previews can be made and shown.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Makes the popups' window a moment from now (hidden), for the previews,
/// the menus and the tooltip.
pub fn create_later() {
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("preview-later".into())
        .spawn(move || {
            std::thread::sleep(CREATE_AFTER);
            let handle = app.clone();
            // One main-thread task makes the window: making a web view
            // waits for it while running other main-thread tasks, and one
            // made inside another hangs the dock.
            crate::surfaces::on_main_when_free(&app, move || {
                let Some(hwnd) = popups::create(&handle) else {
                    return;
                };
                init(hwnd);
                crate::menu::init(hwnd);
                crate::panel::init(hwnd);
                crate::switcher::init(hwnd);
                #[cfg(feature = "bench")]
                if crate::bench::no_flyout() {
                    return;
                }
                crate::flyout::init(hwnd);
            });
        });
    if let Err(err) = spawned {
        warn!(%err, "window previews not available");
    }
}

/// Takes the shared popup window for the previews (hidden).
fn init(hwnd: HWND) {
    PREVIEWS.with(|cell| {
        if let Ok(mut previews) = cell.try_borrow_mut() {
            *previews = Some(Previews {
                hwnd,
                shown: None,
                first: 0,
                preview: None,
                thumbs: Vec::new(),
                visible: false,
                card: None,
                wheel: None,
                wheel_carry: 0,
                revealed: None,
                hovered: false,
                away: false,
                still_at: None,
                token: 0,
                seq: 0,
                look: GlassLook::default(),
                shadow: SurfaceShadow::default(),
                peek: None,
                peek_due: None,
            });
        }
    });
    kaleo_core::win::apps::on_window_closed(Arc::new(|closed| {
        if PEEKING.load(Ordering::Relaxed) {
            on_main(move |previews| previews.peek_closed(closed));
        }
    }));
    info!("window previews ready");
}

/// Shows the previews of `key`'s windows next to its slot. Not while Windows'
/// Start or search is open: they would lie under it, and a click meant for
/// one would land in Start (KD-694). A click on the app closes Start first.
///
/// The popups' window comes a moment after the dock. A rest on an app
/// before then used to do nothing, also once the window was there, until
/// the pointer left the app and came back (KD-376). The last one is kept.
pub fn show(key: String, anchor: PxRect) {
    let Some(app) = APP.get() else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        if !ready() {
            debug!("previews: not ready yet, the pointer's rest is kept");
            EARLY.set(Some(Early {
                key,
                anchor,
                at: Instant::now(),
                clicked: false,
            }));
            return;
        }
        forget_early();
        if kaleo_core::win::apps::start_is_open() {
            debug!("previews: none under Windows' Start");
            return;
        }
        with_previews(|previews| previews.open(key, anchor));
    });
}

/// The popups' page has loaded (it asked what the previews show): what was
/// asked for before their window was there opens now. Only while the
/// pointer is still on the dock; leaving the app has dropped it already.
/// Main thread.
pub fn page_loaded() {
    let Some(early) = EARLY.take() else {
        return;
    };
    let still_there = crate::dock::pointer_on_it();
    if !early_click_stands(early.at.elapsed(), still_there) {
        debug!(
            still_there,
            "previews: what was asked for before they were ready is dropped"
        );
        return;
    }
    // After this call returns: the page that asked is listening by then.
    on_main(move |previews| {
        if previews.shown.is_some() {
            return;
        }
        info!(
            clicked = early.clicked,
            "previews: asked for before they were ready, they open now"
        );
        previews.open(early.key, early.anchor);
    });
}

/// The [`popup::run_soon`] timer that lays the card out after a wheel turn.
/// An id no other timer on the window uses ("KDPR").
const RELAYOUT_TIMER: usize = 0x4B44_5052;

unsafe extern "system" fn relayout(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_previews(Previews::lay_out);
}

/// The [`popup::run_after`] timer that waits [`PEEK_DELAY`] ("KDPK").
const PEEK_TIMER: usize = 0x4B44_504B;

unsafe extern "system" fn peek_due(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_previews(Previews::start_peek);
}

/// The pointer is on the tile of window `id`, or left the tiles (`None`).
pub fn peek(id: Option<String>) {
    on_main(move |previews| previews.peek(id));
}

/// Ends Peek at once, with no fade: the dock is exiting. Main thread.
pub fn end_peek_now() {
    with_previews(Previews::end_peek_now);
}

/// The pointer moved (the wheel hook, main thread). Off the dock and off
/// the card, the previews start to close, as when the dock's page says the
/// pointer left an app: the page can miss that when the pointer leaves the
/// dock in one jump (a fast flick, or right after a drag). Only the step
/// out counts, so a pointer moving about elsewhere starts nothing more.
fn on_move(x: i32, y: i32) {
    with_previews(|previews| {
        let on_dock = crate::dock::takes_pointer(x, y);
        let away = !on_dock && !previews.on_card(x, y);
        if away && !previews.away && previews.shown.is_some() {
            debug!("previews: the pointer left the dock and the card");
            previews.end_peek();
            previews.close_later();
        }
        previews.away = away;
        // A file dragged here from the dock: a rest on a tile picks that
        // window (`drag_hold.rs`). The web view hears no pointer during a
        // drag, so the place comes from this hook.
        if crate::drag_hold::dragging() {
            crate::drag_hold::on_tile(previews.tile_at(x, y));
        }
    });
}

/// The wheel hook's callback, on the main thread.
fn on_wheel(x: i32, y: i32, delta: i32, horizontal: bool) -> bool {
    let mut taken = false;
    with_previews(|previews| taken = previews.wheel(x, y, delta, horizontal));
    taken
}

/// Scrolls the previews so tile `first` is the first in view.
pub fn scroll(first: u32) {
    debug!(first, "previews: scroll");
    on_main(move |previews| {
        previews.first = usize::try_from(first).unwrap_or(0);
        previews.lay_out();
    });
}

/// A click on an app with several windows: its previews open at once, or
/// close if they are already open for it (`docs/dock-behaviour.md`).
pub fn toggle(key: String, anchor: PxRect) {
    let Some(app) = APP.get() else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        let before = EARLY.take();
        if !ready() {
            let kept = before.filter(|early| early.clicked).map(|early| early.key);
            let kept = early_click(kept, key);
            debug!(kept = kept.is_some(), "previews: not ready yet, a click");
            EARLY.set(kept.map(|key| Early {
                key,
                anchor,
                at: Instant::now(),
                clicked: true,
            }));
            return;
        }
        with_previews(|previews| previews.toggle(key, anchor));
    });
}

/// A click on an app that did something other than show its previews
/// (focus, minimise, start): any previews close, as on the taskbar.
pub fn close_for_click() {
    on_main_closing(|previews| {
        if previews.shown.is_some() {
            debug!("previews: closed by a click");
            previews.hide();
        }
    });
}

/// Closes the previews now. Main thread only: a menu about to open calls
/// it, and anything posted would wait until the menu closed.
pub fn hide_now() {
    debug!("previews: closed for a menu");
    forget_early();
    with_previews(Previews::hide);
}

/// Closes the previews shortly, unless the pointer arrives on them or on
/// another app first.
pub fn hide_soon() {
    on_main_closing(|previews| {
        // Nothing shown or on its way: nothing to close.
        if previews.shown.is_some() {
            previews.close_later();
        }
    });
}

/// After [`HIDE_AFTER`], unless something changed: on the card, the
/// previews stay and the check comes again (until the card's own hover
/// arrives and ends it); elsewhere they close. `false`: no thread for the
/// wait, so the caller closes them now.
///
/// Windows says where the pointer is, not the card's hover: the web view
/// can miss the pointer leaving when the card shrinks from under it and
/// the next move is outside its window, and its hover would then keep the
/// card open for good.
fn check_later(token: u64) -> bool {
    std::thread::Builder::new()
        .name("preview-hide".into())
        .spawn(move || {
            std::thread::sleep(HIDE_AFTER);
            on_main(move |previews| {
                if previews.token != token {
                    return;
                }
                // The card's "pointer on me" comes from the web view and can
                // arrive after this; Windows knows where the pointer is now.
                let (x, y) = popup::pointer();
                if previews.on_card(x, y) {
                    if previews.hovered {
                        return;
                    }
                    if check_later(token) {
                        debug!("previews: kept, the pointer is on the card");
                        return;
                    }
                }
                if previews.still_at == Some((x, y)) {
                    debug!("previews: kept, the card moved from under the pointer");
                    return;
                }
                debug!("previews: closed, the pointer left");
                previews.hide();
            });
        })
        .is_ok()
}

pub fn set_hovered(on: bool) {
    debug!(on, "previews: pointer on the card");
    on_main(move |previews| {
        previews.hovered = on;
        if on {
            previews.token += 1;
        }
    });
    if !on {
        hide_soon();
    }
}

/// The UI painted layout `seq`: its thumbnails go on.
pub fn drawn(seq: u32) {
    on_main(move |previews| previews.reveal(seq));
}

/// Turns the thumbnails of layout `seq` on after `DRAWN_WITHIN`, in case the
/// UI never says it painted it.
fn reveal_later(seq: u32) {
    let spawned = std::thread::Builder::new()
        .name("preview-reveal".into())
        .spawn(move || {
            std::thread::sleep(DRAWN_WITHIN);
            on_main(move |previews| previews.reveal(seq));
        });
    if let Err(err) = spawned {
        warn!(%err, "previews wait for the UI only");
    }
}

/// A click on a preview: that window comes forward and the previews close.
pub fn focus(id: &str) {
    crate::apps::focus_window(id);
    on_main(Previews::hide);
}

/// The apps changed: the shown app's windows may have come or gone, or
/// Windows' Start opened over them (KD-694).
pub fn apps_changed() {
    on_main(|previews| {
        if previews.shown.is_none() {
            return;
        }
        if kaleo_core::win::apps::start_is_open() {
            debug!("previews: closed, Windows' Start opened over them");
            previews.hide();
        } else {
            previews.lay_out();
        }
    });
}

/// Previews are on screen, or on their way. Main thread.
pub fn showing() -> bool {
    let mut on = false;
    with_previews(|previews| on = previews.shown.is_some());
    on
}

/// Transparency effects went off with the previews open: they take the
/// dock's tone, as previews opened now would. Main thread.
pub fn retone(look: GlassLook) {
    with_previews(|previews| {
        previews.look = look;
        if let Some(preview) = previews.preview.as_mut()
            && preview.look != look
        {
            preview.look = look;
            set_shown(Some(preview));
            if let Some(app) = APP.get() {
                let _ = PreviewChanged(Some(preview.clone())).emit_to(app, popups::LABEL);
            }
        }
    });
}

/// What the previews show now (for a UI that reloads).
pub fn current() -> Option<WindowPreview> {
    SHOWN.lock().ok().and_then(|shown| shown.clone())
}

fn set_shown(preview: Option<&WindowPreview>) {
    if let Ok(mut shown) = SHOWN.lock() {
        *shown = preview.cloned();
    }
}

impl Previews {
    /// Opens on `key`'s windows, or goes on showing them.
    fn open(&mut self, key: String, anchor: PxRect) {
        self.token += 1;
        if self.shown.as_ref().is_none_or(|(shown, _)| *shown != key) {
            self.first = 0;
        }
        self.shown = Some((key, anchor));
        self.lay_out();
    }

    /// Opens on `key`'s windows from the first one, or closes if they are
    /// what it shows.
    fn toggle(&mut self, key: String, anchor: PxRect) {
        let open = self.visible && self.shown.as_ref().is_some_and(|(shown, _)| *shown == key);
        if open {
            debug!("previews: closed by a click on their app");
            self.hide();
            return;
        }
        self.token += 1;
        self.first = 0;
        self.shown = Some((key, anchor));
        self.lay_out();
    }

    /// Keeps the thumbnails of windows still open and starts new ones.
    /// Returns the windows that have one, and each one's size (`None`:
    /// minimised, and Windows has no picture of it).
    fn sync_thumbs<'a>(
        &mut self,
        windows: &'a [DockWindowInfo],
    ) -> (Vec<&'a DockWindowInfo>, Vec<Source>) {
        let mut thumbs = Vec::with_capacity(windows.len());
        let mut shown = Vec::with_capacity(windows.len());
        let mut sources = Vec::with_capacity(windows.len());
        for window in windows {
            let Ok(id) = window.id.parse::<u64>() else {
                continue;
            };
            let thumb = if let Some(at) = self.thumbs.iter().position(|(source, ..)| *source == id)
            {
                self.thumbs.swap_remove(at)
            } else {
                match Thumbnail::register(self.hwnd, hwnd_of(id)) {
                    Ok(thumb) => (id, thumb, Rect::default(), false),
                    Err(err) => {
                        warn!(%err, "no preview for a window");
                        continue;
                    }
                }
            };
            sources.push(thumb.1.picture_size(hwnd_of(id)));
            thumbs.push(thumb);
            shown.push(window);
        }
        self.thumbs = thumbs;
        (shown, sources)
    }

    /// Moves the window to `card` and clips it to the card's corners. Shows
    /// it if it wasn't, behind its veil until the blur is there.
    fn place_card(&mut self, card: Rect, scale: f64) -> bool {
        if let Err(err) = popup::place(self.hwnd, card) {
            warn!(%err, "could not place the previews");
            return false;
        }
        if !self.visible {
            popup::veil(self.hwnd);
            popup::show(self.hwnd);
            popups::blur(true);
            self.visible = true;
        }
        popup::round(
            self.hwnd,
            card.width(),
            card.height(),
            kaleo_core::appbar::to_px(CARD_RADIUS, scale),
        );
        self.card = Some(card);
        true
    }

    /// The window first: whatever was in it goes (the tooltip, never an
    /// open menu), before the thumbnails are drawn into it. `Some(true)`:
    /// something went. `None`: a menu is open, the previews are closed.
    fn take_window(&mut self) -> Option<bool> {
        if self.visible {
            return Some(false);
        }
        let Some(covered) = popups::claim(Role::Previews) else {
            self.hide();
            return None;
        };
        Some(covered)
    }

    /// What is behind the card, read as it first shows: once the desktop is
    /// drawn without what went (`covered`). While the card is on screen the
    /// look is kept: read again, it would read the card.
    fn read_look(&mut self, card: Rect, scale: f64, covered: bool) {
        if self.visible {
            return;
        }
        if covered {
            popup::settle();
        }
        self.look = crate::tone::look_behind(card, scale, "previews", crate::tone::OpensFrom::Dock);
    }

    fn lay_out(&mut self) {
        let Some((key, anchor)) = self.shown.clone() else {
            return;
        };
        let windows = APPS
            .lock()
            .ok()
            .and_then(|apps| apps.iter().find(|app| app.key == key).cloned());
        let Some(app) = windows.filter(|app| !app.windows.is_empty()) else {
            debug!("previews: closed, the app has no windows");
            self.hide();
            return;
        };
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let Some(covered) = self.take_window() else {
            return;
        };

        let (windows, sources) = self.sync_thumbs(&app.windows);

        let slot = Rect {
            left: dock.window.left + anchor.x,
            top: dock.window.top + anchor.y,
            right: dock.window.left + anchor.x + anchor.width,
            bottom: dock.window.top + anchor.y + anchor.height,
        };
        let area = kaleo_core::win::monitor::work_area(dock.monitor).unwrap_or(dock.monitor);
        let Some(PreviewLayout {
            card,
            tiles,
            first,
            visible,
        }) = layout(
            &sources, slot, dock.glass, area, dock.edge, dock.scale, self.first,
        )
        else {
            self.hide();
            return;
        };
        self.read_look(card, dock.scale, covered);
        self.note_still_pointer();
        let opens = !self.visible;
        if !self.place_card(card, dock.scale) {
            return;
        }
        if opens {
            debug!(windows = app.windows.len(), "previews: shown");
        }
        self.shadow
            .show(self.hwnd, card, CARD_RADIUS, dock.scale, self.look.dark);
        if self.wheel.is_none() {
            self.wheel = WheelHook::install(on_wheel, Some(on_move));
            if self.wheel.is_none() {
                warn!("the wheel can't scroll the previews");
            }
        }

        let px = |rect: Rect| PxRect {
            x: rect.left,
            y: rect.top,
            width: rect.width(),
            height: rect.height(),
        };
        for ((_, _, at, live), (tile, source)) in
            self.thumbs.iter_mut().zip(tiles.iter().zip(&sources))
        {
            *at = tile.thumb;
            *live = source.is_some() && tile.shown;
        }
        self.first = first;
        self.seq = self.seq.wrapping_add(1);
        let preview = WindowPreview {
            seq: self.seq,
            key,
            name: app.name.clone(),
            tiles: windows
                .iter()
                .zip(&tiles)
                .zip(&sources)
                .map(|((window, tile), source)| PreviewTile {
                    id: window.id.clone(),
                    title: window.title.clone(),
                    minimized: source.is_none(),
                    frame: px(tile.frame),
                    thumb: px(tile.thumb),
                    shown: tile.shown,
                })
                .collect(),
            first: u32::try_from(first).unwrap_or(0),
            visible: u32::try_from(visible).unwrap_or(0),
            look: self.look,
        };
        debug!(seq = self.seq, first, visible, "previews: laid out");
        set_shown(Some(&preview));
        self.preview = Some(preview.clone());
        self.keep_peek();
        self.revealed = None;
        if let Some(app) = APP.get() {
            let _ = PreviewChanged(Some(preview)).emit_to(app, popups::LABEL);
        }
        reveal_later(self.seq);
    }

    /// Before the card moves: a pointer on it is kept as `still_at`, and
    /// one that moved since is forgotten.
    fn note_still_pointer(&mut self) {
        let pointer = popup::pointer();
        if self.on_card(pointer.0, pointer.1) {
            self.still_at = Some(pointer);
        } else if self.still_at != Some(pointer) {
            self.still_at = None;
        }
    }

    /// Layout `seq` is painted (or waited long enough for): its thumbnails
    /// go on, once.
    fn reveal(&mut self, seq: u32) {
        let current = self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.seq == seq);
        if !current || self.revealed == Some(seq) {
            return;
        }
        self.revealed = Some(seq);
        for (_, thumb, at, live) in &self.thumbs {
            if let Err(err) = thumb.show(*at, *live) {
                warn!(%err, "a preview could not be drawn");
            }
        }
    }

    /// Clears the card first, while the web view can still paint, so the
    /// next show starts from empty glass rather than the last app's card.
    /// Starts the close: see [`check_later`].
    fn close_later(&mut self) {
        self.token += 1;
        if !check_later(self.token) {
            self.hide();
        }
    }

    /// The window whose tile is at the screen point `x`, `y`: one wholly
    /// in view, as only those are drawn.
    fn tile_at(&self, x: i32, y: i32) -> Option<String> {
        let card = self.card.filter(|_| self.visible)?;
        let (x, y) = (x - card.left, y - card.top);
        let tiles = &self.preview.as_ref()?.tiles;
        let tile = tiles.iter().find(|tile| {
            let frame = tile.frame;
            tile.shown
                && x >= frame.x
                && x < frame.x + frame.width
                && y >= frame.y
                && y < frame.y + frame.height
        })?;
        Some(tile.id.clone())
    }

    /// The screen point `x`, `y` (physical pixels) is on the card.
    fn on_card(&self, x: i32, y: i32) -> bool {
        self.visible
            && self.card.is_some_and(|card| {
                x >= card.left && x < card.right && y >= card.top && y < card.bottom
            })
    }

    /// A wheel turn: over the card it scrolls by whole tiles and is taken,
    /// so the window behind the card doesn't scroll too.
    fn wheel(&mut self, x: i32, y: i32, delta: i32, horizontal: bool) -> bool {
        if !self.on_card(x, y) {
            return false;
        }
        let (by, carry) = wheel_tiles(self.wheel_carry, delta, horizontal);
        self.wheel_carry = carry;
        let Some(preview) = &self.preview else {
            return true;
        };
        let count = preview.tiles.len();
        let visible = usize::try_from(preview.visible).unwrap_or(count);
        let to = scrolled(self.first, by, count, visible);
        if to != self.first {
            debug!(first = to, "previews: scroll");
            self.first = to;
            // Later, not here: the hook can run while the main thread is
            // inside the dock's own work (Windows calls it from a window
            // move, such as the dock shrinking after the pointer left),
            // and the layout needs the dock. CI saw that turn get lost.
            // A timer, as Tauri runs main-thread work at once when asked
            // from the main thread.
            popup::run_soon(self.hwnd, RELAYOUT_TIMER, Some(relayout));
        }
        true
    }

    /// The pointer is on a tile (`Some`) or left the tiles: Peek waits,
    /// moves to that tile's window, or ends.
    fn peek(&mut self, id: Option<String>) {
        let Some(id) = id else {
            self.end_peek();
            return;
        };
        if !self.visible {
            return;
        }
        self.peek_due = Some(id);
        if self.peek.is_some() {
            self.start_peek();
        } else {
            popup::run_after(self.hwnd, PEEK_TIMER, PEEK_DELAY, Some(peek_due));
        }
    }

    /// Peeks at the tile the pointer rests on, if it is still one in view.
    fn start_peek(&mut self) {
        let Some(id) = self.peek_due.take() else {
            return;
        };
        if self.peek.as_ref().is_some_and(|(on, _)| *on == id) {
            return;
        }
        let tile = self.preview.as_ref().and_then(|preview| {
            preview
                .tiles
                .iter()
                .find(|tile| tile.id == id && tile.shown)
        });
        let (Some(_), Ok(source)) = (tile, id.parse::<u64>()) else {
            return;
        };
        // The tile's own word is whether it shows the icon.
        let target = hwnd_of(source);
        let minimized = kaleo_core::win::apps::is_minimized(target);
        let below = crate::dock::hwnd();
        let shown = if let Some((on, peek)) = self.peek.as_mut() {
            peek.aim(target, minimized, below).map(|()| *on = id)
        } else {
            let fade = kaleo_core::win::theme::animations_on();
            Peek::show(target, minimized, below, fade).map(|peek| {
                debug!("previews: peek on");
                PEEKING.store(true, Ordering::Relaxed);
                self.peek = Some((id, peek));
            })
        };
        if let Err(err) = shown {
            warn!(%err, "previews: peek not shown");
            self.end_peek();
            return;
        }
        self.raise();
    }

    /// The card back on top of Peek, its shadow right below it: Peek goes
    /// below the dock, which may be above the card.
    fn raise(&mut self) {
        let (Some(card), Some(dock)) = (self.card, crate::dock::geometry()) else {
            return;
        };
        if popup::place(self.hwnd, card).is_ok() {
            self.shadow
                .show(self.hwnd, card, CARD_RADIUS, dock.scale, self.look.dark);
        }
    }

    /// Ends Peek: the peeked window and its thumbnail go at once, the
    /// surface fades.
    fn end_peek(&mut self) {
        self.peek_due = None;
        popup::stop_soon(self.hwnd, PEEK_TIMER);
        if self.peek.take().is_some() {
            PEEKING.store(false, Ordering::Relaxed);
            debug!("previews: peek off");
        }
    }

    fn end_peek_now(&mut self) {
        self.peek_due = None;
        popup::stop_soon(self.hwnd, PEEK_TIMER);
        if let Some((_, peek)) = self.peek.take() {
            peek.end_now();
            PEEKING.store(false, Ordering::Relaxed);
            debug!("previews: peek off");
        }
    }

    /// Another program's window closed during Peek: its faded thumbnail
    /// goes. The peeked window's own tile going ends Peek (`keep_peek`).
    fn peek_closed(&self, closed: isize) {
        if let Some((_, peek)) = &self.peek {
            peek.forget(closed);
        }
    }

    /// Peek ends when the window it shows is no longer a tile in view.
    fn keep_peek(&mut self) {
        let gone = self.peek.as_ref().is_some_and(|(on, _)| {
            self.preview.as_ref().is_none_or(|preview| {
                !preview
                    .tiles
                    .iter()
                    .any(|tile| tile.id == *on && tile.shown)
            })
        });
        if gone {
            self.end_peek();
        }
    }

    fn hide(&mut self) {
        self.end_peek();
        if self.shown.is_some() {
            debug!("previews: hidden");
        }
        self.token += 1;
        self.shown = None;
        self.first = 0;
        self.hovered = false;
        self.away = false;
        self.still_at = None;
        self.card = None;
        self.wheel = None;
        self.wheel_carry = 0;
        self.thumbs.clear();
        self.revealed = None;
        set_shown(None);
        if self.preview.take().is_some()
            && let Some(app) = APP.get()
        {
            let _ = PreviewChanged(None).emit_to(app, popups::LABEL);
        }
        if self.visible {
            self.shadow.hide();
            popup::hide(self.hwnd);
            self.visible = false;
        }
        popups::release(Role::Previews);
    }
}
