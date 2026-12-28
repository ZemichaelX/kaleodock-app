//! The tray's panels: a big Clear glass panel in the popups' shared web
//! view (`popups`). The Wi-Fi, sound and battery tiles open the Control
//! Center (Figma 882:43423); the clock opens its flyout (Figma 882:43448);
//! the chevron before other apps' icons opens Hidden icons (Figma
//! 462:27334). What opened it shows Panel = Open (solid accent/tile) for
//! as long as it is open. The dock's Search button opens Start search
//! (Figma 689:64611, `search`), lined up with the Start button rather than
//! centred over what opened it.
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
//! Its height follows what it shows, so the UI lays it out and says how big
//! it is (`drawn`). The window takes all the room beside the dock as it
//! opens, clipped to one clear pixel, and never moves until it has closed
//! (`PanelFrame`): the clip is set to the card in it, and only then is it
//! revealed. A later size glides: the page draws its card growing or
//! shrinking from its edge at the dock, inside a clip that holds both
//! sizes, and the glass and the shadow keep step with it (KD-416).
//!
//! Nothing of a panel shows before the page has drawn that panel's own
//! content (docs/windows.md, Panels). The page draws it invisible
//! (`Prepare`), the window is sized and clipped to it, then the page fades
//! it in on the compositor (`Show`) while its shadow fades in with it.
//! Closing fades it out (`Leave`) and the window goes when the page says
//! the fade is done (`left`), or after `LEAVE_WITHIN`. A panel opened while
//! another shows waits for the other to fade out: the page never swaps
//! what a visible panel shows.
//!
//! While the Control Center is open the tray thread reads its radios,
//! brightness, microphone and devices (`tray::watch_control`); closed,
//! nothing is read.
//!
//! Everything here runs on the main thread, where the window lives.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::appbar::{Edge, Rect, to_px};
use kaleo_core::edit;
use kaleo_core::flyout::{
    EDIT_LOOK_GAP, EditFront, EditGoes, PanelFrame, Unseen, across, around, early_click,
    early_click_stands, edit_goes, glide, place, room, start_aligned,
};
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{GlassLook, PanelChanged, PanelKind, PanelStage, PanelView, PxRect, TrayTile};
use crate::popups::{self, Role};

/// The Control Center's width (Figma 882:43423), in DIP.
pub const CONTROL_WIDTH_DIP: f64 = 360.0;
/// The clock's flyout's width (Figma 882:43448), in DIP.
pub const CLOCK_WIDTH_DIP: f64 = 320.0;
/// Hidden icons' width (Figma 462:27334), in DIP.
pub const HIDDEN_WIDTH_DIP: f64 = 216.0;
/// Start search's width (Figma 689:64611), in DIP.
pub const SEARCH_WIDTH_DIP: f64 = 680.0;
/// The notifications list (Figma 463:27308): its glass card's width.
pub const NOTIFICATIONS_WIDTH_DIP: f64 = 380.0;
/// The File shelf's flyout (Figma 932:41930): its glass card's width.
pub const SHELF_WIDTH_DIP: f64 = 340.0;
/// The keyboard layouts (Figma 462:27482): the card's width.
pub const LANGUAGE_WIDTH_DIP: f64 = 296.0;
/// Each panel's height before the UI has measured one, in DIP: about its
/// main view.
const FIRST_CONTROL_HEIGHT_DIP: f64 = 340.0;
const FIRST_CLOCK_HEIGHT_DIP: f64 = 400.0;
const FIRST_HIDDEN_HEIGHT_DIP: f64 = 150.0;
const FIRST_SEARCH_HEIGHT_DIP: f64 = 560.0;
/// The page's own first height for it (src/notifications/BellPanel.tsx).
const FIRST_NOTIFICATIONS_HEIGHT_DIP: f64 = 480.0;
/// The flyout with nothing parked: its head, one line and its foot.
const FIRST_SHELF_HEIGHT_DIP: f64 = 180.0;
/// The list with two layouts: its head, two rows and its link.
const FIRST_LANGUAGE_HEIGHT_DIP: f64 = 188.0;
/// A big panel's corner radius (Figma 882:43423), in DIP.
pub const RADIUS_DIP: f64 = 20.0;
/// Edit dock's (KD-417).
const EDIT_RADIUS_DIP: f64 = 24.0;
/// The longest the panel waits for the UI to draw it. Past it, the page
/// is told to show what it has of this panel (never another panel's).
const DRAWN_WITHIN: Duration = Duration::from_millis(400);
/// The same before the UI has laid out its first panel.
const FIRST_DRAWN_WITHIN: Duration = Duration::from_secs(1);
/// The page's fade in and out (ControlCenter.css `--panel-in` and
/// `--panel-out`: the Island's new and old content times); the shadow
/// fades with it.
const FADE_IN: Duration = Duration::from_millis(260);
const FADE_OUT: Duration = Duration::from_millis(120);
/// The longest a closing panel waits for the page's fade to end.
const LEAVE_WITHIN: Duration = Duration::from_millis(300);
/// How often the shadow's fade steps: about a frame.
const FADE_STEP_MS: u32 = 16;
/// The same for a card that glides: as often as Windows' timers go.
const GLIDE_STEP_MS: u32 = 10;
/// How long after the page's word a growing card's glass starts to follow.
const GLASS_LAG: Duration = Duration::from_millis(32);
/// The longest glide the page may ask for (ControlCenter.css
/// `--panel-glide` is 240 ms).
const GLIDE_MAX: Duration = Duration::from_millis(600);
/// How long after the panel lost the keyboard a click on its own tile is
/// still the click that closed it: the press took the keyboard, the click
/// comes with the release. Windows' double-click time is about this.
const CLOSING_CLICK: Duration = Duration::from_millis(500);
/// Timer ids on the popups' window ("KDPC", "KDPR", "KDPL", "KDPF", "KDPG").
const CLOSE_TIMER: usize = 0x4B44_5043;
const REVEAL_TIMER: usize = 0x4B44_5052;
const LEAVE_TIMER: usize = 0x4B44_504C;
const FADE_TIMER: usize = 0x4B44_5046;
const GLIDE_TIMER: usize = 0x4B44_5047;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of what is open, for `current` to read from any thread.
static SHOWN: Mutex<Option<PanelView>> = Mutex::new(None);

/// What opens a panel: one of our tiles, or the chevron before other apps'
/// icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opener {
    Tile(TrayTile),
    Overflow,
    /// The dock's Search button.
    Search,
    /// The tray's bell: the notifications list.
    Bell,
    /// The File shelf's tile in the dock: its flyout.
    Shelf,
    /// The tray's language tile: the keyboard layouts.
    Language,
    /// "Edit dock" in the dock's own menu.
    Edit,
}

impl Opener {
    /// What the page says was pressed; `None` for "More apps" and "More
    /// widgets", which open a menu, not a panel.
    pub fn of(opener: crate::ipc::PanelOpener) -> Option<Self> {
        use crate::ipc::PanelOpener as Pressed;
        Some(match opener {
            Pressed::Battery => Self::Tile(TrayTile::Battery),
            Pressed::Wifi => Self::Tile(TrayTile::Wifi),
            Pressed::Sound => Self::Tile(TrayTile::Sound),
            Pressed::Clock => Self::Tile(TrayTile::Clock),
            Pressed::Overflow => Self::Overflow,
            Pressed::Search => Self::Search,
            Pressed::Bell => Self::Bell,
            Pressed::Shelf => Self::Shelf,
            Pressed::Language => Self::Language,
            Pressed::MoreApps | Pressed::MoreWidgets => return None,
        })
    }
}

struct Open {
    seq: u32,
    kind: PanelKind,
    tile: Opener,
    /// What opened it on the screen (for search, the Start button).
    anchor: Rect,
    /// Its window, still for as long as it is open.
    frame: PanelFrame,
    /// Its card on the screen now, also in the middle of a glide.
    rect: Rect,
    size_dip: (f64, f64),
    scale: f64,
    /// Its look, and what it waits for before it shows.
    unseen: Unseen<GlassLook>,
    edge: Edge,
    keyboard: bool,
    /// It takes the keyboard when revealed; not while an icon is dragged.
    focus: bool,
    revealed: bool,
    stage: PanelStage,
    /// The most height it may take, in DIP: the room beside the dock.
    room_dip: f64,
    /// The most width it may take, in DIP.
    across_dip: f64,
    /// When the press that opened it was taken up.
    opened: Instant,
    /// When that press reached the app: earlier, where another panel had
    /// to fade out first.
    clicked: Instant,
}

/// A click that opens a panel, kept while the one on screen fades out.
#[derive(Clone, Copy)]
struct Request {
    tile: Opener,
    anchor: PxRect,
    keyboard: bool,
    focus: bool,
    at: Instant,
}

/// The shadow's fade: from `from` to `to` alpha over `length`.
#[derive(Clone, Copy)]
struct Fade {
    started: Instant,
    length: Duration,
    from: u8,
    to: u8,
}

impl Fade {
    /// The alpha now, eased out (fast, then settling), and whether it is
    /// done.
    fn now(&self) -> (u8, bool) {
        let t = if self.length.is_zero() {
            1.0
        } else {
            (self.started.elapsed().as_secs_f64() / self.length.as_secs_f64()).min(1.0)
        };
        let eased = 1.0 - (1.0 - t).powi(3);
        let alpha = f64::from(self.from) + (f64::from(self.to) - f64::from(self.from)) * eased;
        // In 0..=255 by construction.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let alpha = alpha.round().clamp(0.0, 255.0) as u8;
        (alpha, t >= 1.0)
    }
}

/// The card on its way from one size to another.
#[derive(Clone, Copy)]
struct Glide {
    started: Instant,
    length: Duration,
    from: Rect,
    to: Rect,
}

impl Glide {
    /// Where the card is now, and whether it has arrived.
    fn now(&self) -> (Rect, bool) {
        let part = self.started.elapsed().as_secs_f64() / self.length.as_secs_f64();
        (glide(self.from, self.to, part), part >= 1.0)
    }
}

struct Panels {
    hwnd: HWND,
    seq: u32,
    open: Option<Open>,
    /// The heights the UI last measured (Control Center, clock, Hidden
    /// icons, search), so the next panel of that kind opens close to it.
    last_height_dip: [f64; 8],
    /// The tile whose panel closed when it lost the keyboard, and when:
    /// its tile's click, landing just after, must not open it again.
    lost_keyboard: Option<(Opener, Instant)>,
    /// How often Edit dock has looked for the window in front since it lost
    /// the keyboard, and found none ([`edit_goes`]).
    front_looks: u32,
    painted: bool,
    /// The look the last panel had: the next one is drawn in it while the
    /// screen behind it is read.
    last_look: Option<GlassLook>,
    shadow: SurfaceShadow,
    fade: Option<Fade>,
    glide: Option<Glide>,
    /// The panel to open once the one on screen has faded out.
    next: Option<Request>,
}

thread_local! {
    static PANELS: RefCell<Option<Panels>> = const { RefCell::new(None) };
    /// The last click on a tile from before the popups' window was there,
    /// and when it was made: it opens its panel once the popups' page has
    /// loaded (`page_loaded`).
    static EARLY: RefCell<Option<(Request, Instant)>> = const { RefCell::new(None) };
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
                    FIRST_SEARCH_HEIGHT_DIP,
                    FIRST_NOTIFICATIONS_HEIGHT_DIP,
                    FIRST_SHELF_HEIGHT_DIP,
                    FIRST_LANGUAGE_HEIGHT_DIP,
                    edit::HEIGHT_DIP,
                ],
                lost_keyboard: None,
                front_looks: 0,
                painted: false,
                last_look: None,
                shadow: SurfaceShadow::default(),
                fade: None,
                glide: None,
                next: None,
            });
        }
    });
    info!("panels ready");
}

/// The popups' window is made and the panels have it. Main thread.
fn ready() -> bool {
    PANELS.with(|cell| cell.try_borrow().is_ok_and(|panels| panels.is_some()))
}

/// The blur behind the panel that is open stays black: it goes on in
/// `look`. Main thread.
pub fn retone(look: GlassLook) {
    with_panels(|panels| {
        if let Some(open) = panels.open.as_mut()
            && open.unseen.take(look)
        {
            panels.publish();
        }
    });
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
    let request = Request {
        tile,
        anchor,
        keyboard,
        focus,
        at: Instant::now(),
    };
    if !ready() {
        // The popups' window comes a moment after the dock. A click
        // before then used to do nothing: in the dock's first second a
        // tile looked dead. The last one is kept and opens its panel once
        // the popups' page has loaded.
        EARLY.with(|early| {
            let mut early = early.borrow_mut();
            let kept = early.take().map(|(kept, _)| kept.tile);
            *early = early_click(kept, tile).map(|_| (request, Instant::now()));
            debug!(?tile, kept = early.is_some(), "panels: not ready yet");
        });
        return;
    }
    // A click now is the newer wish: nothing from before opens over it.
    EARLY.with(|early| early.borrow_mut().take());
    on_main(move |panels| {
        debug!(?tile, open = panels.open.is_some(), "panels: tile clicked");
        let shown = panels.open.as_ref().map(|open| (open.tile, open.stage));
        // A press on the tile takes the keyboard from its panel, which
        // closes it, before the click arrives: that click closed it. Only
        // the next click is that click, whatever stage the panel is in.
        let lost = panels.lost_keyboard.take();
        match shown {
            Some((_, PanelStage::Leave)) => {
                // It is fading out: what the click opens comes after,
                // unless the click is on the tile of the closing panel.
                panels.next = (Some(tile) != shown.map(|(tile, _)| tile)).then_some(request);
            }
            Some((open, _)) if open == tile => {
                debug!(?tile, "panels: closed by its tile");
                panels.close();
            }
            Some(_) => panels.switch(request),
            None => {
                if lost.is_some_and(|(lost, at)| lost == tile && at.elapsed() < CLOSING_CLICK) {
                    debug!(?tile, "panels: closed by its tile, as it lost the keyboard");
                    return;
                }
                panels.open(request);
            }
        }
    });
}

/// "Edit dock" in the dock's menu. `keyboard`: the menu was opened from the
/// keyboard, which goes back to the dock afterwards. Main thread.
pub fn open_edit(keyboard: bool) {
    // The keyboard may go to the dock and back while it is open. Losing it
    // from there to another app closes it as well.
    if let Some(dock) = crate::dock::hwnd()
        && !popup::watch_deactivate(dock, on_dock_deactivate)
    {
        warn!("panels: the dock can't tell when it loses the keyboard");
    }
    let request = Request {
        tile: Opener::Edit,
        // The whole dock, wherever that is: `open` knows.
        anchor: PxRect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        },
        keyboard,
        focus: true,
        at: Instant::now(),
    };
    let mut opened = false;
    with_panels(|panels| {
        panels.lost_keyboard = None;
        if panels.open.is_some() {
            panels.switch(request);
        } else {
            panels.open(request);
        }
        opened = panels.open.is_some();
    });
    if !opened {
        warn!("panels: Edit dock did not open");
        crate::apps::return_keyboard();
    }
}

/// Edit dock's window on the screen while it can be seen: its page's
/// origin. Main thread.
pub fn edit_window() -> Option<Rect> {
    let mut window = None;
    with_edit(|panels| {
        let open = panels.open.as_ref();
        window = open
            .filter(|open| open.revealed)
            .map(|open| open.frame.window);
    });
    window
}

/// Runs `work` if Edit dock is open and not on its way out.
fn with_edit(work: impl FnOnce(&mut Panels)) {
    with_panels(|panels| {
        let open = panels.open.as_ref();
        if open.is_some_and(|open| open.kind == PanelKind::Edit && open.stage != PanelStage::Leave)
        {
            work(panels);
        }
    });
}

/// Edit dock takes the keyboard again, from the dock. Main thread.
pub fn focus_edit() {
    with_edit(|panels| {
        if let Some(open) = &panels.open {
            take_keyboard(panels.hwnd, open.seq, open.kind);
        }
    });
}

/// Esc in the dock while it is edited: done. Main thread.
pub fn close_edit(why: &str) {
    with_edit(|panels| {
        info!(why, "panels: Edit dock is done");
        panels.close();
    });
}

/// Something took the whole screen: Edit dock goes, and the keyboard stays
/// where it is now. Main thread.
pub fn edit_put_away(why: &str) {
    with_edit(|panels| {
        info!(why, "panels: Edit dock put away");
        panels.close_quietly();
    });
}

/// The dock lost the keyboard. It has it while it is edited only through
/// the panel or a shortcut: with another app in front, the panel closes.
fn on_dock_deactivate(_dock: HWND) {
    with_edit(|panels| popup::run_soon(panels.hwnd, CLOSE_TIMER, Some(close_soon)));
}

/// The popups' page has loaded (it asked what is open): a click on a tile
/// from before the popups' window was there opens its panel now, so the
/// page can draw it. Only while whoever clicked is still at the dock: the
/// pointer is on it, or it has the keyboard for a click made with Enter.
/// Otherwise the panel would open behind their back. Main thread.
pub fn page_loaded() {
    let Some((request, at)) = EARLY.with(|early| early.borrow_mut().take()) else {
        return;
    };
    let still_there = if request.keyboard {
        // SAFETY: no arguments; it only reads which window is in front.
        let front = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        crate::dock::hwnd().is_some_and(|dock| dock == front)
    } else {
        crate::dock::pointer_on_it()
    };
    let tile = request.tile;
    if !early_click_stands(at.elapsed(), still_there) {
        debug!(
            ?tile,
            still_there, "panels: the click from before they were ready is dropped"
        );
        return;
    }
    // After this call returns: the page that asked is listening by then.
    on_main(move |panels| {
        if panels.open.is_some() {
            return;
        }
        info!(
            ?tile,
            "panels: the click from before they were ready opens it"
        );
        panels.open(request);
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
        if open.stage == PanelStage::Show {
            let (seq, kind) = (open.seq, open.kind);
            take_keyboard(panels.hwnd, seq, kind);
        }
    });
}

/// Hidden icons on the screen, in physical pixels, if it is open: its card.
/// Main thread.
pub fn hidden_rect() -> Option<Rect> {
    hidden(|open| open.rect)
}

/// And its window, whose top left is its page's origin.
pub fn hidden_window() -> Option<Rect> {
    hidden(|open| open.frame.window)
}

fn hidden(of: impl Fn(&Open) -> Rect) -> Option<Rect> {
    let mut rect = None;
    with_panels(|panels| {
        rect = panels
            .open
            .as_ref()
            .filter(|open| open.kind == PanelKind::Hidden && open.revealed)
            .map(of);
    });
    rect
}

/// Hands panel `seq` the keyboard: its window to the front, then its page.
/// The panel shows and moves meanwhile: a page still busy drawing it gets
/// the keyboard when it is done (KD-334).
fn take_keyboard(hwnd: HWND, seq: u32, kind: PanelKind) {
    let Some(app) = APP.get() else {
        return;
    };
    let wanted = move || {
        SHOWN.lock().is_ok_and(|shown| {
            shown
                .as_ref()
                .is_some_and(|view| view.seq == seq && view.stage == PanelStage::Show)
        })
    };
    popups::take_keyboard(app, hwnd, wanted, move |took| {
        if !took.agreed {
            warn!("panels: Windows kept the keyboard elsewhere");
        }
        // `held`: the longest this thread stood still for it.
        info!(
            seq,
            ?kind,
            agreed = took.agreed,
            tries = took.tries,
            waited = popups::ms(took.waited),
            held = popups::ms(took.held),
            ms = popups::ms(took.total),
            "panels: keyboard"
        );
    });
}

/// The UI laid panel `seq` out at `width` x `height` DIP and drew it in
/// `look`. For a size that changed while it shows, the page draws the way
/// there over `glide` ms once this call returns, on
/// `kaleo_core::flyout::glide`'s curve; 0: it is drawn at that size at once.
pub fn drawn(seq: u32, width: f64, height: f64, glide: u32, look: GlassLook) {
    let glide = Duration::from_millis(glide.into()).min(GLIDE_MAX);
    on_main(move |panels| {
        panels.painted = true;
        panels.drawn_in(seq, look);
        panels.sized(seq, (width, height), glide);
    });
}

/// The page faded panel `seq` out: its window goes.
pub fn left(seq: u32) {
    on_main(move |panels| {
        if panels
            .open
            .as_ref()
            .is_some_and(|open| open.seq == seq && open.stage == PanelStage::Leave)
        {
            panels.gone();
        }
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
        let Some(open) = panels
            .open
            .as_ref()
            .filter(|open| open.stage != PanelStage::Leave)
        else {
            return;
        };
        // Edit dock is for the dock: a press there is one of its own.
        let own = opener == Some(open.tile)
            || (on_icon && open.kind == PanelKind::Hidden)
            || open.kind == PanelKind::Edit;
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

/// Closes the panel for a taskbar shortcut that sends the keyboard to the
/// dock: the keyboard isn't given back first, or it would land on the
/// window it came from after the shortcut moved it. Edit dock stays: the
/// keyboard goes from it to the dock it edits. Main thread.
pub fn close_for_keys() {
    with_panels(|panels| {
        let kind = panels.open.as_ref().map(|open| open.kind);
        if kind == Some(PanelKind::Edit) {
            return;
        }
        if !panels.close_quietly() {
            info!("panels: closed for a shortcut");
        }
    });
}

/// Something was chosen in Start search: it closes, and the keyboard goes
/// with what was chosen (`keep_keyboard` false) or back to where it was
/// (`true`, a result copied). Main thread.
pub fn close_search(keep_keyboard: bool) {
    with_panels(|panels| {
        if panels
            .open
            .as_ref()
            .is_none_or(|open| open.kind != PanelKind::Search)
        {
            return;
        }
        if keep_keyboard {
            panels.close();
        } else if !panels.close_quietly() {
            info!("panels: search closed for what was chosen");
        }
    });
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
            .filter(|open| open.stage == PanelStage::Show)
            .map(|open| open.tile)
        {
            if tile == Opener::Edit {
                let front = popup::front();
                let looks = panels.front_looks;
                let is = match front {
                    None => EditFront::Nothing,
                    Some(front) if front == panels.hwnd || crate::dock::hwnd() == Some(front) => {
                        EditFront::Edited
                    }
                    Some(_) => EditFront::Another,
                };
                let goes = edit_goes(is, looks);
                panels.front_looks = match goes {
                    EditGoes::LooksAgain => looks + 1,
                    EditGoes::Stays | EditGoes::Closes => 0,
                };
                match goes {
                    EditGoes::Stays => {
                        if looks > 0 {
                            info!(looks, "panels: Edit dock stays, the front was empty");
                        }
                    }
                    EditGoes::LooksAgain => {
                        popup::run_after(panels.hwnd, CLOSE_TIMER, EDIT_LOOK_GAP, Some(close_soon));
                    }
                    EditGoes::Closes => {
                        let front = popup::kind_for_the_log(front);
                        info!(
                            looks,
                            front, "panels: Edit dock closed, it is not in front any more"
                        );
                        panels.close_quietly();
                    }
                }
                return;
            }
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
            warn!("panels: the UI did not draw the panel in time; shown as it is");
            panels.give_up_reading();
            panels.reveal(seq);
        }
    });
}

unsafe extern "system" fn leave_late(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_panels(|panels| {
        if panels
            .open
            .as_ref()
            .is_some_and(|open| open.stage == PanelStage::Leave)
        {
            debug!("panels: gone before the UI said its fade ended");
            panels.gone();
        }
    });
}

unsafe extern "system" fn fade_step(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    with_panels(|panels| {
        let Some(fade) = panels.fade else {
            popup::stop_soon(hwnd, id);
            return;
        };
        let (alpha, done) = fade.now();
        panels.shadow.set_alpha(alpha);
        if done {
            panels.fade = None;
            popup::stop_soon(hwnd, id);
            if fade.to == u8::MAX {
                panels.settle_blur();
            }
        }
    });
}

unsafe extern "system" fn glide_step(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    with_panels(|panels| {
        let (Some(glide), Some(open)) = (panels.glide, panels.open.as_mut()) else {
            popup::stop_soon(hwnd, id);
            return;
        };
        let (rect, done) = glide.now();
        if done {
            popup::stop_soon(hwnd, id);
            panels.glide = None;
        }
        if rect != open.rect || done {
            open.rect = rect;
            panels.follow(done);
        }
        if done {
            panels.settle_blur();
        }
    });
}

/// Reads the screen at `rect`, behind panel `seq`, off this thread, while
/// the page draws the panel: one after the other took a tenth of a second on
/// a PC without a graphics card (KD-428). The panel's own window isn't in the
/// way: it is hidden or clipped to one clear pixel until the panel is
/// revealed, which waits for this.
fn read_behind(seq: u32, rect: Rect, scale: f64) {
    drop(tauri::async_runtime::spawn_blocking(move || {
        let seen = crate::tone::read_behind(rect, scale, "panel", crate::tone::OpensFrom::Dock);
        on_main(move |panels| panels.toned(seq, rect, seen));
    }));
}

/// The panel a tile opens: the clock its flyout, the chevron Hidden icons,
/// the others the Control Center.
fn kind_of(tile: Opener) -> PanelKind {
    match tile {
        Opener::Tile(TrayTile::Clock) => PanelKind::Clock,
        Opener::Tile(_) => PanelKind::Control,
        Opener::Overflow => PanelKind::Hidden,
        Opener::Search => PanelKind::Search,
        Opener::Bell => PanelKind::Notifications,
        Opener::Shelf => PanelKind::Shelf,
        Opener::Language => PanelKind::Language,
        Opener::Edit => PanelKind::Edit,
    }
}

/// A panel's corner radius, in DIP.
const fn radius_dip(kind: PanelKind) -> f64 {
    match kind {
        PanelKind::Edit => EDIT_RADIUS_DIP,
        _ => RADIUS_DIP,
    }
}

/// A height in DIP as the page is told it: whole, rounded down so the
/// page never takes a part of a pixel more than there is.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_dip(dip: f64) -> u32 {
    if dip.is_finite() && dip > 0.0 {
        dip.floor().min(f64::from(u32::MAX)) as u32
    } else {
        0
    }
}

fn width_dip(kind: PanelKind) -> f64 {
    match kind {
        PanelKind::Control => CONTROL_WIDTH_DIP,
        PanelKind::Clock => CLOCK_WIDTH_DIP,
        PanelKind::Hidden => HIDDEN_WIDTH_DIP,
        PanelKind::Search => SEARCH_WIDTH_DIP,
        PanelKind::Notifications => NOTIFICATIONS_WIDTH_DIP,
        PanelKind::Shelf => SHELF_WIDTH_DIP,
        PanelKind::Language => LANGUAGE_WIDTH_DIP,
        PanelKind::Edit => edit::WIDTH_DIP,
    }
}

fn window_name(kind: PanelKind) -> &'static str {
    match kind {
        PanelKind::Control => "Kaleo Dock Control Center",
        PanelKind::Clock => "Kaleo Dock clock",
        PanelKind::Hidden => "Kaleo Dock hidden icons",
        PanelKind::Search => "Kaleo Dock search",
        PanelKind::Notifications => "Kaleo Dock notifications",
        PanelKind::Shelf => "Kaleo Dock file shelf",
        PanelKind::Language => "Kaleo Dock keyboard",
        PanelKind::Edit => "Kaleo Dock Edit dock",
    }
}

/// Where a panel is placed from: centred on what opened it, or for search
/// starting where the Start button starts.
fn center_of(kind: PanelKind, anchor: Rect, size_dip: (f64, f64), scale: f64) -> (i32, i32) {
    if kind == PanelKind::Search {
        start_aligned(anchor, size_dip, scale)
    } else {
        (
            i32::midpoint(anchor.left, anchor.right),
            i32::midpoint(anchor.top, anchor.bottom),
        )
    }
}

impl Panels {
    fn last_height(&mut self, kind: PanelKind) -> &mut f64 {
        let [
            control,
            clock,
            hidden,
            search,
            notifications,
            file_shelf,
            language,
            edit_dock,
        ] = &mut self.last_height_dip;
        match kind {
            PanelKind::Control => control,
            PanelKind::Clock => clock,
            PanelKind::Hidden => hidden,
            PanelKind::Search => search,
            PanelKind::Notifications => notifications,
            PanelKind::Shelf => file_shelf,
            PanelKind::Language => language,
            PanelKind::Edit => edit_dock,
        }
    }

    /// The panel's size, the room beside the dock and the width of the
    /// screen across it, in DIPs.
    fn size_for(
        &mut self,
        kind: PanelKind,
        dock: &crate::dock::Geometry,
    ) -> ((f64, f64), f64, f64) {
        let mut size_dip = (width_dip(kind), *self.last_height(kind));
        // No panel is taller than the room beside the dock: its page is
        // told the room and scrolls inside it.
        let mut room_dip = room(dock.edge, dock.glass, dock.monitor, dock.scale);
        if kind == PanelKind::Edit {
            // It has one height from first to last.
            let work = crate::widgets::area().map(|(_, height)| height);
            room_dip = edit::height_dip(room_dip, work);
            size_dip.1 = room_dip;
        }
        size_dip.1 = size_dip.1.min(room_dip);
        // Nor wider than the screen: search is, on a portrait one (KD-116).
        let across_dip = across(dock.edge, dock.glass, dock.monitor, dock.scale);
        size_dip.0 = size_dip.0.min(across_dip);
        (size_dip, room_dip, across_dip)
    }

    fn open(&mut self, request: Request) {
        let Request {
            tile,
            anchor,
            keyboard,
            focus,
            at: clicked,
        } = request;
        let hid = self.hide().is_some();
        let Some(claimed) = popups::claim(Role::Panel) else {
            debug!("panels: a menu has the window");
            return;
        };
        // The menu Edit dock is chosen in has only just gone.
        let covered = hid || claimed || tile == Opener::Edit;
        let Some(dock) = crate::dock::geometry() else {
            debug!("panels: the dock is not placed");
            popups::release(Role::Panel);
            return;
        };
        let kind = kind_of(tile);
        let tile_rect = if kind == PanelKind::Edit {
            dock.glass
        } else {
            Rect {
                left: dock.window.left + anchor.x,
                top: dock.window.top + anchor.y,
                right: dock.window.left + anchor.x + anchor.width,
                bottom: dock.window.top + anchor.y + anchor.height,
            }
        };
        popups::rename(Role::Panel, window_name(kind));
        let (size_dip, room_dip, across_dip) = self.size_for(kind, &dock);
        if matches!(kind, PanelKind::Search | PanelKind::Edit) {
            crate::search::opened(room_dip);
        }
        if kind == PanelKind::Edit {
            crate::edit::opened();
        }
        let at = |size_dip| {
            place(
                dock.edge,
                dock.glass,
                dock.monitor,
                center_of(kind, tile_rect, size_dip, dock.scale),
                size_dip,
                dock.scale,
            )
        };
        let rect = at(size_dip);
        let frame = PanelFrame::new(dock.edge, at((size_dip.0, room_dip)), rect);
        if covered {
            popup::settle();
        }
        let solid = crate::tone::solid_look(crate::tone::OpensFrom::Dock);
        let unseen = solid.map_or_else(|| Unseen::guessed(self.guess()), Unseen::known);
        self.seq = self.seq.wrapping_add(1);
        if kind == PanelKind::Control {
            crate::tray::watch_control(true);
        }
        self.open = Some(Open {
            seq: self.seq,
            kind,
            tile,
            anchor: tile_rect,
            frame,
            rect,
            size_dip,
            scale: dock.scale,
            unseen,
            edge: dock.edge,
            keyboard,
            focus,
            revealed: false,
            stage: PanelStage::Prepare,
            room_dip,
            across_dip,
            opened: Instant::now(),
            clicked,
        });
        if solid.is_none() {
            read_behind(self.seq, rect, dock.scale);
        }
        // The window is clipped to one clear pixel before the page is told
        // what to draw: whatever it drew before can't be seen.
        popup::veil(self.hwnd);
        self.publish();
        // Windows' blur behind can't fade: it comes on once the panel has
        // faded in, and goes as it starts to fade out.
        popups::blur(false);
        if let Err(err) = popup::place(self.hwnd, frame.window) {
            warn!(%err, "panels: could not place the panel");
        }
        popup::show(self.hwnd);
        self.wait_for_page();
        info!(
            seq = self.seq,
            ?kind,
            ?tile,
            keyboard,
            focus,
            "panels: opened"
        );
    }

    /// The look the page draws a panel in before the screen behind it has
    /// been read: the last panel's, most often the same, unless the dock has
    /// the other tone by now.
    fn guess(&self) -> GlassLook {
        let bare = crate::tone::OpensFrom::Dock.bare();
        self.last_look
            .filter(|last| last.dark == bare.dark)
            .unwrap_or(bare)
    }

    /// The screen behind panel `seq`, at `rect`, was read. In another look
    /// than the guess the page draws it once more before any of it shows.
    fn toned(&mut self, seq: u32, rect: Rect, seen: crate::tone::Seen) {
        let Some(open) = self
            .open
            .as_mut()
            .filter(|open| open.seq == seq && open.unseen.is_guess())
        else {
            return;
        };
        // Solid since: nothing behind it counts any more.
        let look = crate::tone::solid_look(crate::tone::OpensFrom::Dock)
            .unwrap_or_else(|| crate::tone::take(rect, "panel", seen));
        self.last_look = Some(look);
        if open.unseen.was_read(open.opened.elapsed(), look) {
            debug!(seq, ?look, "panels: another look than the last one");
            self.publish();
        }
        self.reveal_drawn(seq);
    }

    /// The panel shows now, and what is behind it is still being read:
    /// guard, in the dock's tone, reads on anything.
    fn give_up_reading(&mut self) {
        let Some((seq, rect, scale)) = self
            .open
            .as_ref()
            .filter(|open| open.unseen.is_guess())
            .map(|open| (open.seq, open.rect, open.scale))
        else {
            return;
        };
        warn!(seq, "panels: the screen behind it was not read in time");
        self.toned(
            seq,
            rect,
            crate::tone::unread(scale, "panel", crate::tone::OpensFrom::Dock),
        );
    }

    /// The page drew panel `seq` in `look`.
    fn drawn_in(&mut self, seq: u32, look: GlassLook) {
        if let Some(open) = self.open.as_mut().filter(|open| open.seq == seq) {
            open.unseen.was_drawn(open.opened.elapsed(), look);
        }
    }

    /// Reveals panel `seq` once what is behind it has been read and the
    /// page has drawn it in the look that takes.
    fn reveal_drawn(&mut self, seq: u32) {
        let ready = self
            .open
            .as_ref()
            .is_some_and(|open| open.unseen.may_show());
        if ready {
            self.reveal(seq);
        }
    }

    /// Reveals the panel as it is if the page doesn't draw it in time.
    fn wait_for_page(&self) {
        let within = if self.painted {
            DRAWN_WITHIN
        } else {
            FIRST_DRAWN_WITHIN
        };
        let wait = u32::try_from(within.as_millis()).unwrap_or(400);
        // SAFETY: a timer on our own window; `reveal_late` stops it.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(
                Some(self.hwnd),
                REVEAL_TIMER,
                wait,
                Some(reveal_late),
            )
        };
    }

    /// Tells every window what is open now, at which stage.
    fn publish(&self) {
        set_shown(self.open.as_ref().map(|open| PanelView {
            seq: open.seq,
            kind: open.kind,
            tile: match open.tile {
                Opener::Tile(tile) => Some(tile),
                Opener::Overflow
                | Opener::Search
                | Opener::Bell
                | Opener::Shelf
                | Opener::Language
                | Opener::Edit => None,
            },
            keyboard: open.keyboard,
            look: open.unseen.look(),
            edge: open.edge.into(),
            stage: open.stage,
            room: Some(whole_dip(open.room_dip)),
            across: Some(whole_dip(open.across_dip)),
            frame: Some(crate::ipc::PanelFrame {
                height: open.frame.window.height().max(0).unsigned_abs(),
                foot: open.frame.foot.max(0).unsigned_abs(),
            }),
        }));
    }

    /// Another tile was clicked while a panel shows: it fades out, and the
    /// new one opens once it has gone. One still being drawn goes at once:
    /// nothing of it was seen.
    fn switch(&mut self, request: Request) {
        if self.open.as_ref().is_some_and(|open| open.revealed) {
            debug!("panels: switching");
            self.next = Some(request);
            self.leave();
        } else {
            self.open(request);
        }
    }

    /// The UI's size for `seq`: its card is placed to it, then revealed
    /// (first time), or changes to it in its window over `glide` (it
    /// changed while open).
    fn sized(&mut self, seq: u32, size_dip: (f64, f64), glide: Duration) {
        let Some(kind) = self
            .open
            .as_ref()
            .filter(|open| open.seq == seq && open.stage != PanelStage::Leave)
            .map(|open| open.kind)
        else {
            return;
        };
        // The page keeps to the room it was told; a page that did not is
        // cut at it, never drawn over the dock or off the screen.
        let (across_dip, room_dip) = self.open.as_ref().map_or((f64::MAX, f64::MAX), |open| {
            (open.across_dip, open.room_dip)
        });
        let size_dip = (size_dip.0.min(across_dip), size_dip.1.min(room_dip));
        if size_dip.1.is_finite() && size_dip.1 > 0.0 {
            *self.last_height(kind) = size_dip.1;
        }
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let size = (to_px(size_dip.0, open.scale), to_px(size_dip.1, open.scale));
        if !open.revealed {
            open.size_dip = size_dip;
            if let Some(dock) = crate::dock::geometry() {
                let placed = place(
                    dock.edge,
                    dock.glass,
                    dock.monitor,
                    center_of(open.kind, open.anchor, size_dip, open.scale),
                    size_dip,
                    open.scale,
                );
                open.frame = PanelFrame::new(dock.edge, open.frame.window, placed);
            }
            open.rect = open.frame.card(size);
        } else if size_dip != open.size_dip {
            open.size_dip = size_dip;
            let to = open.frame.card(size);
            let ms = popups::ms(glide);
            debug!(seq, ?size_dip, glide = ms, "panels: resized");
            self.go(to, glide);
        }
        self.reveal_drawn(seq);
    }

    /// The card on screen goes to `to`, over `glide` or at once.
    fn go(&mut self, to: Rect, glide: Duration) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if glide.is_zero() {
            popup::stop_soon(self.hwnd, GLIDE_TIMER);
            self.glide = None;
            open.rect = to;
            self.follow(true);
            self.settle_blur();
            return;
        }
        // The page draws every size on the way itself, its rounded edge
        // too: the clip holds the whole way from the start, so nothing the
        // page has drawn is cut.
        let way = open.frame.inside(around(open.rect, to));
        popup::round_region(self.hwnd, way, to_px(radius_dip(open.kind), open.scale));
        if !popup::glass_follows(self.hwnd) {
            // Windows 10's blur would fill that whole clip.
            popups::blur(false);
        }
        // The page starts when this call has returned, and what it draws is
        // on screen a frame or two later. The glass is never the taller of
        // the two: bare glass past the card's edge shows, a strip of card
        // whose blur comes a moment later doesn't.
        let lag = if to.height() > open.rect.height() {
            GLASS_LAG
        } else {
            Duration::ZERO
        };
        self.glide = Some(Glide {
            started: Instant::now() + lag,
            length: glide,
            from: open.rect,
            to,
        });
        // SAFETY: a timer on our own window; `glide_step` stops it.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(
                Some(self.hwnd),
                GLIDE_TIMER,
                GLIDE_STEP_MS,
                Some(glide_step),
            )
        };
    }

    /// The glass and the shadow go where the card is; at rest, the clip too.
    fn follow(&mut self, rest: bool) {
        let Some(open) = self.open.as_ref() else {
            return;
        };
        let card = open.frame.inside(open.rect);
        let radius = to_px(radius_dip(open.kind), open.scale);
        if rest {
            popup::round_at(self.hwnd, card, radius);
        } else {
            popup::glass_at(self.hwnd, card, radius);
        }
        // As far as the panel's own fade has it.
        let alpha = match (self.fade, open.stage) {
            (Some(fade), _) => fade.now().0,
            (None, PanelStage::Leave) => 0,
            (None, _) => u8::MAX,
        };
        self.shadow.show_faded(
            self.hwnd,
            open.rect,
            radius_dip(open.kind),
            open.scale,
            open.unseen.look().dark,
            alpha,
        );
    }

    /// Windows' blur comes on once the panel has faded in and, where it
    /// follows the clip, its card has come to rest.
    fn settle_blur(&self) {
        let shown = self
            .open
            .as_ref()
            .is_some_and(|open| open.stage == PanelStage::Show);
        let gliding = self.glide.is_some() && !popup::glass_follows(self.hwnd);
        if shown && self.fade.is_none() && !gliding {
            popups::blur(true);
        }
    }

    /// The page drew panel `seq` (still invisible): the window is clipped
    /// to it, and the page and the shadow fade it in.
    fn reveal(&mut self, seq: u32) {
        let Some(open) = self
            .open
            .as_mut()
            .filter(|open| open.seq == seq && !open.revealed)
        else {
            return;
        };
        open.revealed = true;
        open.stage = PanelStage::Show;
        popup::stop_soon(self.hwnd, REVEAL_TIMER);
        popup::round_at(
            self.hwnd,
            open.frame.inside(open.rect),
            to_px(radius_dip(open.kind), open.scale),
        );
        let (rect, scale, dark, focus) =
            (open.rect, open.scale, open.unseen.look().dark, open.focus);
        let kind = open.kind;
        let (read, page, relooked) = open.unseen.parts();
        let part = |part: Option<Duration>| part.map_or(-1, popups::whole_ms);
        let times = (
            popups::ms(open.clicked.elapsed()),
            popups::ms(open.opened.saturating_duration_since(open.clicked)),
            part(read),
            part(page),
            relooked,
        );
        self.shadow
            .show_faded(self.hwnd, rect, radius_dip(open.kind), scale, dark, 0);
        self.fade_shadow(FADE_IN, 255);
        self.publish();
        if focus {
            take_keyboard(self.hwnd, seq, kind);
        }
        // From the click to the panel on screen, `ms`: a press must never
        // look dead, and nothing in a panel is waited for that takes long.
        // Its parts (KD-428): `queued` until the panel was opened (another
        // one fading out counts), and from there, side by side, `read` until
        // the screen behind it was read and `page` until the page had drawn
        // it; -1 is never. `relooked`: in another look than the guess, so the
        // page was asked once more.
        let (ms, queued, read, page, relooked) = times;
        info!(
            seq,
            ?kind,
            ms,
            queued,
            read,
            page,
            relooked,
            "panels: shown"
        );
    }

    /// Fades the shadow from where it is to `to` over `length`, a step a
    /// frame.
    fn fade_shadow(&mut self, length: Duration, to: u8) {
        let from = self.fade.map_or(255 - to, |fade| fade.now().0);
        self.fade = Some(Fade {
            started: Instant::now(),
            length,
            from,
            to,
        });
        // SAFETY: a timer on our own window; `fade_step` stops it.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(
                Some(self.hwnd),
                FADE_TIMER,
                FADE_STEP_MS,
                Some(fade_step),
            )
        };
    }

    /// The panel on screen fades out; `gone` takes the window away once
    /// the page says the fade ended, or after `LEAVE_WITHIN`.
    fn leave(&mut self) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        open.stage = PanelStage::Leave;
        popup::stop_soon(self.hwnd, CLOSE_TIMER);
        popups::blur(false);
        self.fade_shadow(FADE_OUT, 0);
        self.publish();
        let wait = u32::try_from(LEAVE_WITHIN.as_millis()).unwrap_or(300);
        // SAFETY: a timer on our own window; `leave_late` stops it.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(
                Some(self.hwnd),
                LEAVE_TIMER,
                wait,
                Some(leave_late),
            )
        };
    }

    /// The faded-out panel's window goes; a panel clicked meanwhile opens.
    fn gone(&mut self) {
        let next = self.next.take();
        self.hide();
        if let Some(next) = next {
            self.open(next);
        }
    }

    /// Takes the panel off the screen at once, without giving the keyboard
    /// back: for what takes the window from it (a menu), and for the end
    /// of a fade out.
    fn hide(&mut self) -> Option<Open> {
        let open = self.open.take()?;
        self.next = None;
        popup::stop_soon(self.hwnd, REVEAL_TIMER);
        popup::stop_soon(self.hwnd, LEAVE_TIMER);
        popup::stop_soon(self.hwnd, FADE_TIMER);
        popup::stop_soon(self.hwnd, GLIDE_TIMER);
        self.fade = None;
        self.glide = None;
        self.shadow.hide();
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        popups::release(Role::Panel);
        if open.kind == PanelKind::Control {
            crate::tray::watch_control(false);
        }
        if matches!(open.kind, PanelKind::Search | PanelKind::Edit) {
            crate::search::closed();
        }
        if open.kind == PanelKind::Edit {
            crate::edit::ended();
        }
        set_shown(None);
        Some(open)
    }

    /// Closes the panel: it fades out if it was seen, and the keyboard goes
    /// back at once, to the dock if it was opened from the keyboard, else
    /// to the window that had it.
    fn close(&mut self) {
        let keyboard = self.open.as_ref().is_some_and(|open| open.keyboard);
        if self.close_quietly() {
            return;
        }
        info!(keyboard, "panels: closed");
        if keyboard {
            crate::shortcut::refocus_dock();
        } else {
            crate::apps::return_keyboard();
        }
    }

    /// Closes the panel without giving the keyboard back: what was chosen
    /// in it takes the front. `true` if nothing was open (or it was
    /// already closing).
    fn close_quietly(&mut self) -> bool {
        let Some(open) = self.open.as_ref() else {
            return true;
        };
        if open.revealed {
            if open.stage == PanelStage::Leave {
                return true;
            }
            self.next = None;
            self.leave();
        } else {
            self.hide();
        }
        false
    }
}
