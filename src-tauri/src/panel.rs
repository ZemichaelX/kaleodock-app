//! The tray's panels: a big Clear glass panel in the popups' shared web
//! view (`popups`). The Wi-Fi, sound and battery tiles open the Control
//! Center (Figma 882:43423); the clock opens its flyout (Figma 882:43448);
//! the chevron before other apps' icons opens Hidden icons (Figma
//! 462:27334). What opened it shows Panel = Open (solid accent/tile) for
//! as long as it is open.
//!
//! Hidden icons can also open in the middle of a drag (the pointer rests
//! on the chevron with an icon): then it doesn't take the keyboard, which
//! would end the drag, until the icon is dropped (`focus_hidden`).
//!
//! A panel opens centred over its tile, the flyout gap (12 px) off the
//! dock, and takes the keyboard. It closes on a second click on its tile,
//! Esc, a click anywhere else (it loses the keyboard, or the dock reports
//! a press away from its tile), the dock's shortcut, or a menu opening.
//! Closing gives the keyboard back as a menu does: to the dock if it was
//! opened from the keyboard, else to the window that had it.
//!
//! Its height follows what it shows (the network list is taller), so the
//! UI lays it out and says how big it is (`drawn`); the window is placed
//! and sized to that, still clipped to one clear pixel, and only then
//! revealed. A later size (the list opened) moves and resizes it in place.
//!
//! While the Control Center is open the tray thread reads its radios,
//! brightness, microphone and devices (`tray::watch_control`); closed,
//! nothing is read.
//!
//! Everything here runs on the main thread, where the window lives.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::flyout::place;
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{GlassLook, PanelChanged, PanelKind, PanelView, PxRect, TrayTile};
use crate::popups::{self, Role};

/// The Control Center's width (Figma 882:43423), in DIP.
pub const CONTROL_WIDTH_DIP: f64 = 360.0;
/// The clock's flyout's width (Figma 882:43448), in DIP.
pub const CLOCK_WIDTH_DIP: f64 = 320.0;
/// Hidden icons' width (Figma 462:27334), in DIP.
pub const HIDDEN_WIDTH_DIP: f64 = 216.0;
/// Each panel's height before the UI has measured one, in DIP: about its
/// main view.
const FIRST_CONTROL_HEIGHT_DIP: f64 = 340.0;
const FIRST_CLOCK_HEIGHT_DIP: f64 = 400.0;
const FIRST_HIDDEN_HEIGHT_DIP: f64 = 150.0;
/// A big panel's corner radius (Figma 882:43423), in DIP.
pub const RADIUS_DIP: f64 = 20.0;
/// The longest the panel waits for the UI to lay it out, then shows anyway.
const DRAWN_WITHIN: Duration = Duration::from_millis(150);
/// The same before the UI has laid out its first panel.
const FIRST_DRAWN_WITHIN: Duration = Duration::from_secs(1);
/// How long after the panel lost the keyboard a click on its own tile is
/// still the click that closed it: the press took the keyboard, the click
/// comes with the release. Windows' double-click time is about this.
const CLOSING_CLICK: Duration = Duration::from_millis(500);
/// Timer ids on the popups' window ("KDPC", "KDPR").
const CLOSE_TIMER: usize = 0x4B44_5043;
const REVEAL_TIMER: usize = 0x4B44_5052;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of what is open, for `current` to read from any thread.
static SHOWN: Mutex<Option<PanelView>> = Mutex::new(None);

/// What opens a panel: one of our tiles, or the chevron before other apps'
/// icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opener {
    Tile(TrayTile),
    Overflow,
}

impl From<crate::ipc::PanelOpener> for Opener {
    fn from(opener: crate::ipc::PanelOpener) -> Self {
        use crate::ipc::PanelOpener as Pressed;
        match opener {
            Pressed::Battery => Self::Tile(TrayTile::Battery),
            Pressed::Wifi => Self::Tile(TrayTile::Wifi),
            Pressed::Sound => Self::Tile(TrayTile::Sound),
            Pressed::Clock => Self::Tile(TrayTile::Clock),
            Pressed::Overflow => Self::Overflow,
        }
    }
}

struct Open {
    seq: u32,
    kind: PanelKind,
    tile: Opener,
    center: (i32, i32),
    rect: Rect,
    size_dip: (f64, f64),
    scale: f64,
    look: GlassLook,
    keyboard: bool,
    /// It takes the keyboard when revealed; not while an icon is dragged.
    focus: bool,
    revealed: bool,
}

struct Panels {
    hwnd: HWND,
    seq: u32,
    open: Option<Open>,
    /// The heights the UI last measured (Control Center, clock, Hidden
    /// icons), so the next panel of that kind opens close to it.
    last_height_dip: [f64; 3],
    /// The tile whose panel closed when it lost the keyboard, and when:
    /// its tile's click, landing just after, must not open it again.
    lost_keyboard: Option<(Opener, Instant)>,
    painted: bool,
    shadow: SurfaceShadow,
}

thread_local! {
    static PANELS: RefCell<Option<Panels>> = const { RefCell::new(None) };
}

fn with_panels(f: impl FnOnce(&mut Panels)) {
    PANELS.with(|cell| {
        if let Ok(mut panels) = cell.try_borrow_mut()
            && let Some(panels) = panels.as_mut()
        {
            f(panels);
        }
    });
}

fn on_main(f: impl FnOnce(&mut Panels) + Send + 'static) {
    if let Some(app) = APP.get() {
        let _ = app.run_on_main_thread(move || with_panels(f));
    }
}

/// From now on panels can be opened.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Takes the shared popup window for the panels (hidden). Main thread.
pub fn init(hwnd: HWND) {
    PANELS.with(|cell| {
        if let Ok(mut panels) = cell.try_borrow_mut() {
            *panels = Some(Panels {
                hwnd,
                seq: 0,
                open: None,
                last_height_dip: [
                    FIRST_CONTROL_HEIGHT_DIP,
                    FIRST_CLOCK_HEIGHT_DIP,
                    FIRST_HIDDEN_HEIGHT_DIP,
                ],
                lost_keyboard: None,
                painted: false,
                shadow: SurfaceShadow::default(),
            });
        }
    });
    info!("panels ready");
}

/// The popups' window is made and the panels have it. Main thread.
fn ready() -> bool {
    PANELS.with(|cell| cell.try_borrow().is_ok_and(|panels| panels.is_some()))
}

/// What is open now, for a page that (re)loads.
pub fn current() -> Option<PanelView> {
    SHOWN.lock().ok().and_then(|shown| shown.clone())
}

fn set_shown(view: Option<PanelView>) {
    if let Ok(mut shown) = SHOWN.lock() {
        shown.clone_from(&view);
    }
    // To every window: the popups' page draws the panel, the dock's marks
    // its tile open.
    if let Some(app) = APP.get()
        && let Err(err) = PanelChanged(view).emit(app)
    {
        warn!(%err, "panels: the UI was not told");
    }
}

/// A click on a tray tile or the chevron (or Enter on it): its panel
/// opens, or closes if it is the one open. `anchor` is the tile in the dock
/// window. `focus`: it takes the keyboard (not in the middle of a drag).
pub fn toggle(tile: Opener, anchor: PxRect, keyboard: bool, focus: bool) {
    if !ready() {
        // The popups' window comes a moment after the dock: a click
        // before then does nothing, as on a menu.
        debug!(?tile, "panels: not ready yet");
        return;
    }
    on_main(move |panels| {
        debug!(?tile, open = panels.open.is_some(), "panels: tile clicked");
        if panels.open.as_ref().is_some_and(|open| open.tile == tile) {
            debug!(?tile, "panels: closed by its tile");
            panels.close();
            return;
        }
        // A press on the tile takes the keyboard from its panel, which
        // closes it, before the click arrives: that click closed it.
        let lost = panels.lost_keyboard.take();
        if panels.open.is_none()
            && lost.is_some_and(|(lost, at)| lost == tile && at.elapsed() < CLOSING_CLICK)
        {
            debug!(?tile, "panels: closed by its tile, as it lost the keyboard");
            return;
        }
        panels.open(tile, anchor, keyboard, focus);
    });
}

/// Hidden icons opened in a drag takes the keyboard once the icon is
/// dropped, so a click elsewhere closes it again. Main thread.
pub fn focus_hidden() {
    with_panels(|panels| {
        let Some(open) = panels
            .open
            .as_mut()
            .filter(|open| open.kind == PanelKind::Hidden && !open.focus)
        else {
            return;
        };
        open.focus = true;
        if open.revealed {
            take_keyboard(panels.hwnd);
        }
    });
}

/// Hidden icons on the screen, in physical pixels, if it is open. Main
/// thread.
pub fn hidden_rect() -> Option<Rect> {
    let mut rect = None;
    with_panels(|panels| {
        rect = panels
            .open
            .as_ref()
            .filter(|open| open.kind == PanelKind::Hidden && open.revealed)
            .map(|open| open.rect);
    });
    rect
}

/// Hands the panel the keyboard: its window to the front, then its page.
fn take_keyboard(hwnd: HWND) {
    if !popup::take_foreground(hwnd) {
        warn!("panels: Windows kept the keyboard elsewhere");
    }
    if let Some(app) = APP.get()
        && let Some(window) = app.get_webview_window(popups::LABEL)
    {
        let webview: &tauri::Webview = window.as_ref();
        if let Err(err) = webview.set_focus() {
            warn!(%err, "panels: the panel could not take the keyboard");
        }
    }
}

/// The UI laid panel `seq` out at `width` x `height` DIP.
pub fn drawn(seq: u32, width: f64, height: f64) {
    on_main(move |panels| {
        panels.painted = true;
        panels.sized(seq, (width, height));
    });
}

/// Esc in the panel, or a choice that closes it.
pub fn close(seq: u32) {
    on_main(move |panels| {
        if panels.open.as_ref().is_some_and(|open| open.seq == seq) {
            panels.close();
        }
    });
}

/// A press on the dock: the panel closes, unless the press is on what
/// opened it (`opener`), whose click closes it, or Hidden icons is open and
/// the press is on an app's icon (`on_icon`), which may be dragged into it.
/// The page names what was pressed, so a tile or chevron that moved since
/// the panel opened (an icon dropped into Hidden icons shifts the chevron)
/// is still known. Main thread (an IPC command).
pub fn dock_pressed(on_icon: bool, opener: Option<Opener>) {
    with_panels(|panels| {
        let Some(open) = panels.open.as_ref() else {
            return;
        };
        let own = opener == Some(open.tile) || (on_icon && open.kind == PanelKind::Hidden);
        debug!(own, "panels: a press on the dock");
        if !own {
            debug!("panels: closed by a press on the dock");
            panels.close();
        }
    });
}

/// Closes the panel and gives the keyboard back (the dock's shortcut).
/// Main thread.
pub fn close_now() {
    with_panels(Panels::close);
}

/// Takes the panel off the screen for what takes the window from it (a
/// menu), which takes the keyboard too. Main thread.
pub fn hide_now() {
    with_panels(|panels| {
        panels.hide();
    });
}

/// The popups' window lost the keyboard: something else was clicked.
pub fn on_deactivate(hwnd: HWND) {
    popup::run_soon(hwnd, CLOSE_TIMER, Some(close_soon));
}

unsafe extern "system" fn close_soon(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_panels(|panels| {
        if let Some(tile) = panels
            .open
            .as_ref()
            .filter(|open| open.revealed)
            .map(|open| open.tile)
        {
            debug!("panels: lost the keyboard");
            panels.lost_keyboard = Some((tile, Instant::now()));
            panels.close();
        }
    });
}

unsafe extern "system" fn reveal_late(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_panels(|panels| {
        if let Some(seq) = panels
            .open
            .as_ref()
            .filter(|open| !open.revealed)
            .map(|open| open.seq)
        {
            debug!("panels: revealed before the UI answered");
            panels.reveal(seq);
        }
    });
}

/// The panel a tile opens: the clock its flyout, the chevron Hidden icons,
/// the others the Control Center.
fn kind_of(tile: Opener) -> PanelKind {
    match tile {
        Opener::Tile(TrayTile::Clock) => PanelKind::Clock,
        Opener::Tile(_) => PanelKind::Control,
        Opener::Overflow => PanelKind::Hidden,
    }
}

fn width_dip(kind: PanelKind) -> f64 {
    match kind {
        PanelKind::Control => CONTROL_WIDTH_DIP,
        PanelKind::Clock => CLOCK_WIDTH_DIP,
        PanelKind::Hidden => HIDDEN_WIDTH_DIP,
    }
}

fn window_name(kind: PanelKind) -> &'static str {
    match kind {
        PanelKind::Control => "Kaleo Dock Control Center",
        PanelKind::Clock => "Kaleo Dock clock",
        PanelKind::Hidden => "Kaleo Dock hidden icons",
    }
}

impl Panels {
    fn last_height(&mut self, kind: PanelKind) -> &mut f64 {
        let [control, clock, hidden] = &mut self.last_height_dip;
        match kind {
            PanelKind::Control => control,
            PanelKind::Clock => clock,
            PanelKind::Hidden => hidden,
        }
    }

    fn open(&mut self, tile: Opener, anchor: PxRect, keyboard: bool, focus: bool) {
        let hid = self.hide().is_some();
        let Some(claimed) = popups::claim(Role::Panel) else {
            debug!("panels: a menu has the window");
            return;
        };
        let covered = hid || claimed;
        let Some(dock) = crate::dock::geometry() else {
            debug!("panels: the dock is not placed");
            popups::release(Role::Panel);
            return;
        };
        let tile_rect = Rect {
            left: dock.window.left + anchor.x,
            top: dock.window.top + anchor.y,
            right: dock.window.left + anchor.x + anchor.width,
            bottom: dock.window.top + anchor.y + anchor.height,
        };
        let center = (
            i32::midpoint(tile_rect.left, tile_rect.right),
            i32::midpoint(tile_rect.top, tile_rect.bottom),
        );
        let kind = kind_of(tile);
        popups::rename(Role::Panel, window_name(kind));
        let size_dip = (width_dip(kind), *self.last_height(kind));
        let rect = place(
            dock.edge,
            dock.glass,
            dock.monitor,
            center,
            size_dip,
            dock.scale,
        );
        if covered {
            popup::settle();
        }
        let look = crate::tone::look_behind(rect, dock.scale, "panel");
        self.seq = self.seq.wrapping_add(1);
        if kind == PanelKind::Control {
            crate::tray::watch_control(true);
        }
        set_shown(Some(PanelView {
            seq: self.seq,
            kind,
            tile: match tile {
                Opener::Tile(tile) => Some(tile),
                Opener::Overflow => None,
            },
            keyboard,
            look,
        }));
        self.open = Some(Open {
            seq: self.seq,
            kind,
            tile,
            center,
            rect,
            size_dip,
            scale: dock.scale,
            look,
            keyboard,
            focus,
            revealed: false,
        });
        popup::veil(self.hwnd);
        popups::blur(true);
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "panels: could not place the panel");
        }
        popup::show(self.hwnd);
        let within = if self.painted {
            DRAWN_WITHIN
        } else {
            FIRST_DRAWN_WITHIN
        };
        let wait = u32::try_from(within.as_millis()).unwrap_or(150);
        // SAFETY: a timer on our own window; `reveal_late` stops it.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(
                Some(self.hwnd),
                REVEAL_TIMER,
                wait,
                Some(reveal_late),
            )
        };
        info!(
            seq = self.seq,
            ?kind,
            ?tile,
            keyboard,
            focus,
            "panels: opened"
        );
    }

    /// The UI's size for `seq`: placed to it, then revealed (first time)
    /// or moved in place (it changed while open).
    fn sized(&mut self, seq: u32, size_dip: (f64, f64)) {
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let Some(kind) = self
            .open
            .as_ref()
            .filter(|open| open.seq == seq)
            .map(|open| open.kind)
        else {
            return;
        };
        if size_dip.1.is_finite() && size_dip.1 > 0.0 {
            *self.last_height(kind) = size_dip.1;
        }
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if size_dip != open.size_dip {
            open.size_dip = size_dip;
            open.rect = place(
                dock.edge,
                dock.glass,
                dock.monitor,
                open.center,
                size_dip,
                open.scale,
            );
            if let Err(err) = popup::place(self.hwnd, open.rect) {
                warn!(%err, "panels: could not resize the panel");
            }
            if open.revealed {
                popup::round(
                    self.hwnd,
                    open.rect.width(),
                    open.rect.height(),
                    to_px(RADIUS_DIP, open.scale),
                );
                self.shadow
                    .show(self.hwnd, open.rect, RADIUS_DIP, open.scale, open.look.dark);
                debug!(seq, ?size_dip, "panels: resized");
            }
        }
        self.reveal(seq);
    }

    fn reveal(&mut self, seq: u32) {
        let Some(open) = self
            .open
            .as_mut()
            .filter(|open| open.seq == seq && !open.revealed)
        else {
            return;
        };
        open.revealed = true;
        popup::stop_soon(self.hwnd, REVEAL_TIMER);
        popup::round(
            self.hwnd,
            open.rect.width(),
            open.rect.height(),
            to_px(RADIUS_DIP, open.scale),
        );
        self.shadow
            .show(self.hwnd, open.rect, RADIUS_DIP, open.scale, open.look.dark);
        if open.focus {
            take_keyboard(self.hwnd);
        }
        debug!(seq, "panels: revealed");
    }

    /// Takes the panel off the screen without giving the keyboard back.
    fn hide(&mut self) -> Option<Open> {
        let open = self.open.take()?;
        popup::stop_soon(self.hwnd, REVEAL_TIMER);
        self.shadow.hide();
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        popups::release(Role::Panel);
        if open.kind == PanelKind::Control {
            crate::tray::watch_control(false);
        }
        set_shown(None);
        Some(open)
    }

    fn close(&mut self) {
        let Some(open) = self.hide() else {
            return;
        };
        info!(keyboard = open.keyboard, "panels: closed");
        if open.keyboard {
            crate::shortcut::refocus_dock();
        } else {
            crate::apps::return_keyboard();
        }
    }
}
