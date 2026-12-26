//! What the dock shows beside or above it without taking focus, in the
//! popups' shared web view (`popups`), made a second after the dock is on
//! screen and kept hidden until used:
//!
//! - The tooltip (Figma "Dock tooltip" 682:56978, rules 683:69688): an
//!   app's name, and its window count with 2 or more, beside its icon, or
//!   "Start" by the Start button, "Search" by the Search button. The dock
//!   asks for it after the pointer rests for 400 ms and no previews open;
//!   it goes as soon as the pointer
//!   leaves or presses, and is never shown while a menu or previews are
//!   open. Like the menus it is glass with Windows' blur behind it, clipped
//!   to its rounded shape, with the shared shadow in a window under it.
//! - An app dragged off the dock (Figma "Lifted outside" 682:56984, rules
//!   683:69708): its tile, faded, follows the pointer with "Let go to
//!   cancel" under it, until the pointer is back on the dock or the drag
//!   ends (`docs/dock-behaviour.md`). The tile fades as one layer, which a
//!   blur behind the window can't, so for it the window has no blur and no
//!   clip: what the page leaves transparent stays see-through, and nothing
//!   but the tile and its label is drawn.
//!
//! Their width follows their text, so each is shown in two steps: the
//! window is put on screen clipped to one clear pixel, the UI lays it out
//! and answers `flyout_drawn` with its size, and only then is the window
//! sized to it, placed, clipped to its shapes and revealed. If the answer
//! never comes nothing is shown.
//!
//! As each opens, before the UI lays it out, what is behind the room it
//! is placed in is read once (`tone::look_behind`): its tone, and
//! glass/guard on a mixed patch. The room holds what is shown, so the look
//! is never redrawn. A dragged tile keeps the look read where it first
//! showed: read again while it is on screen, it would read itself.
//!
//! Everything here runs on the main thread, where the window lives.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::flyout::{TOOLTIP_RADIUS_DIP, ghost_at, place};
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{APPS, FlyoutChanged, FlyoutContent, FlyoutView, GlassLook, ICONS, PxRect};
use crate::popups::{self, Role};

/// The longest the window waits for the UI to lay something out.
const DRAWN_WITHIN: Duration = Duration::from_millis(150);
/// The same before the UI has laid out its first: the page may still be
/// loading.
const FIRST_DRAWN_WITHIN: Duration = Duration::from_secs(1);
/// Room for the UI to lay out on one line before it is measured, in DIP:
/// the tooltip's widest (`.tooltip`'s max-width) and height, and the
/// dragged tile with its label and the room for the label's shadow.
const ROOM_DIP: (f64, f64) = (320.0, 32.0);
const GHOST_ROOM_DIP: (f64, f64) = (384.0, 134.0);
/// A tray tile's two-line tooltip (Figma 431:24357), at its widest and
/// tallest.
const NOTE_ROOM_DIP: (f64, f64) = (320.0, 52.0);
/// Tray tiles' keys start with this, so the apps changing never hides them.
const TILE_PREFIX: &str = "tile:";
/// The key the dock asks the Start button's tooltip for.
pub const START_KEY: &str = "start";
/// The key the dock asks the Search button's tooltip for.
pub const SEARCH_KEY: &str = "search";
/// The key the dock asks the "More apps" button's tooltip for.
pub const MORE_KEY: &str = "moreApps";
/// The key the dock asks the Show desktop strip's tooltip for.
pub const DESKTOP_KEY: &str = "showDesktop";
/// Timer id on the window ("KDFT").
const GIVE_UP_TIMER: usize = 0x4B44_4654;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of what the UI shows, for `current` to read from any thread.
static SHOWN: Mutex<Option<FlyoutView>> = Mutex::new(None);

/// Where what is shown goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anchor {
    /// Beside the dock, centred on the icon whose centre (on screen,
    /// physical pixels) this is: the tooltip.
    Beside((i32, i32)),
    /// Held by the pointer: an app dragged off the dock.
    Pointer,
}

struct Shown {
    seq: u32,
    key: String,
    anchor: Anchor,
    /// Its size in physical pixels, once laid out and revealed.
    size: Option<(i32, i32)>,
    /// Its corners, in DIP: the window is clipped to them.
    radius_dip: f64,
}

struct Flyout {
    hwnd: HWND,
    seq: u32,
    shown: Option<Shown>,
    /// The UI has laid something out: its page is loaded.
    painted: bool,
    /// The look of what is shown, read from behind it as it opened.
    look: GlassLook,
    shadow: SurfaceShadow,
}

thread_local! {
    static FLYOUT: RefCell<Option<Flyout>> = const { RefCell::new(None) };
}

fn with_flyout(f: impl FnOnce(&mut Flyout)) {
    FLYOUT.with(|cell| {
        if let Ok(mut flyout) = cell.try_borrow_mut()
            && let Some(flyout) = flyout.as_mut()
        {
            f(flyout);
        }
    });
}

fn on_main(f: impl FnOnce(&mut Flyout) + Send + 'static) {
    if let Some(app) = APP.get() {
        let _ = app.run_on_main_thread(move || with_flyout(f));
    }
}

/// From now on the tooltip can be made and shown.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Takes the shared popup window for the tooltip and the dragged icon
/// (hidden). Main thread.
pub fn init(hwnd: HWND) {
    FLYOUT.with(|cell| {
        if let Ok(mut flyout) = cell.try_borrow_mut() {
            *flyout = Some(Flyout {
                hwnd,
                seq: 0,
                shown: None,
                painted: false,
                look: GlassLook {
                    dark: crate::tone::current().is_dark(),
                    guard: 0,
                    help: 0,
                },
                shadow: SurfaceShadow::default(),
            });
        }
    });
    info!("tooltips ready");
}

/// Transparency effects went off with the tooltip or a dragged icon
/// showing: it takes the dock's tone, as one shown now would. Main thread.
pub fn retone(look: GlassLook) {
    with_flyout(|flyout| flyout.look = look);
    if let Some(mut view) = current()
        && view.look != look
    {
        view.look = look;
        set_shown(Some(view));
    }
}

/// What the flyout's UI shows now.
pub fn current() -> Option<FlyoutView> {
    SHOWN.lock().ok().and_then(|shown| shown.clone())
}

fn set_shown(view: Option<FlyoutView>) {
    if let Ok(mut shown) = SHOWN.lock() {
        shown.clone_from(&view);
    }
    if let Some(app) = APP.get()
        && let Err(err) = FlyoutChanged(view).emit_to(app, popups::LABEL)
    {
        warn!(%err, "the flyout's UI was not told");
    }
}

/// The pointer rested on `key`'s slot (`anchor`, in the dock window) and no
/// previews opened: its tooltip shows.
pub fn show_tooltip(key: String, anchor: PxRect) {
    on_main(move |flyout| flyout.show_tooltip(key, anchor));
}

/// The pointer rested on a tray tile (`which`, named for the log and the
/// key): its two lines show beside `anchor`, the tile in the dock window.
/// Any thread.
pub fn show_note(which: &str, title: String, detail: String, anchor: PxRect) {
    let key = format!("{TILE_PREFIX}{which}");
    on_main(move |flyout| {
        flyout.show_label(
            key,
            FlyoutContent::Note { title, detail },
            anchor,
            NOTE_ROOM_DIP,
        );
    });
}

/// What "In use now" needs at most: 256 wide, its title, three rows and
/// its last line (Figma 462:27415).
const IN_USE_ROOM_DIP: (f64, f64) = (256.0, 146.0);
/// Its corners (Figma 462:27415).
const IN_USE_RADIUS_DIP: f64 = 16.0;

/// The pointer rested on the tray's "in use" dots: which app uses what,
/// beside `anchor`, the tile in the dock window. Any thread.
pub fn show_in_use(rows: Vec<crate::ipc::PrivacyRow>, anchor: PxRect) {
    if rows.is_empty() {
        return;
    }
    let key = format!("{TILE_PREFIX}in-use");
    on_main(move |flyout| {
        flyout.show_label(key, FlyoutContent::InUse { rows }, anchor, IN_USE_ROOM_DIP);
    });
}

/// The pointer rested on another app's mirrored tray icon: its tooltip
/// beside `anchor`, the icon in the dock window. A tooltip of two or more
/// lines ("Steam" over "Online") shows as a tile's two lines. Any thread.
pub fn show_icon_tooltip(id: u32, tooltip: &str, anchor: PxRect) {
    let key = format!("{TILE_PREFIX}icon-{id}");
    let mut lines = tooltip
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let Some(title) = lines.next().map(str::to_owned) else {
        return;
    };
    let detail = lines.collect::<Vec<_>>().join(", ");
    on_main(move |flyout| {
        if detail.is_empty() {
            let content = FlyoutContent::Tooltip {
                name: title,
                windows: 0,
            };
            flyout.show_label(key, content, anchor, ROOM_DIP);
        } else {
            let content = FlyoutContent::Note { title, detail };
            flyout.show_label(key, content, anchor, NOTE_ROOM_DIP);
        }
    });
}

/// The pointer left the app, or pressed: the tooltip goes.
pub fn hide_tooltip() {
    on_main(|flyout| {
        if flyout
            .shown
            .as_ref()
            .is_some_and(|shown| matches!(shown.anchor, Anchor::Beside(_)))
        {
            flyout.hide();
        }
    });
}

/// Hides the tooltip now. Main thread: a menu or previews about to show
/// call it.
pub fn hide_now() {
    with_flyout(Flyout::hide);
}

/// The app `key` is dragged off the dock (the pointer moved there): its
/// tile follows the pointer. `None`: back on the dock, it goes.
pub fn drag_outside(key: Option<String>) {
    on_main(move |flyout| match key {
        Some(key) => flyout.ghost(key),
        None => flyout.drag_ended(),
    });
}

/// A drag ended: the dragged tile goes, wherever the pointer is.
pub fn drag_ended() {
    on_main(Flyout::drag_ended);
}

/// The UI laid `seq` out at `width` x `height` DIP: it is sized, placed and
/// revealed.
pub fn drawn(seq: u32, width: f64, height: f64) {
    on_main(move |flyout| flyout.reveal(seq, (width, height)));
}

/// The apps changed: what shows for an app goes once the app is gone.
pub fn apps_changed(keys: Vec<String>) {
    on_main(move |flyout| {
        if flyout.shown.as_ref().is_some_and(|shown| {
            ![START_KEY, SEARCH_KEY, MORE_KEY, DESKTOP_KEY].contains(&shown.key.as_str())
                && !shown.key.starts_with(TILE_PREFIX)
                && !keys.contains(&shown.key)
        }) {
            debug!("flyout: its app is gone");
            flyout.hide();
        }
    });
}

unsafe extern "system" fn give_up(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_flyout(|flyout| {
        if flyout
            .shown
            .as_ref()
            .is_some_and(|shown| shown.size.is_none())
        {
            debug!("flyout: the UI never laid it out");
            flyout.hide();
        }
    });
}

impl Flyout {
    fn show_tooltip(&mut self, key: String, anchor: PxRect) {
        let (name, windows) = if key == START_KEY {
            ("Start".to_owned(), 0)
        } else if key == SEARCH_KEY {
            ("Search".to_owned(), 0)
        } else if key == MORE_KEY {
            ("More apps".to_owned(), 0)
        } else if key == DESKTOP_KEY {
            ("Show desktop".to_owned(), 0)
        } else {
            let app = APPS
                .lock()
                .ok()
                .and_then(|apps| apps.iter().find(|app| app.key == key).cloned());
            let Some(app) = app else {
                return;
            };
            (app.name, app.windows.len())
        };
        let content = FlyoutContent::Tooltip {
            name,
            windows: u32::try_from(windows).unwrap_or(u32::MAX),
        };
        self.show_label(key, content, anchor, ROOM_DIP);
    }

    /// A tooltip beside `anchor` (in the dock window), in `room` DIP at
    /// most. Not while a menu, previews or a dragged app show.
    fn show_label(
        &mut self,
        key: String,
        content: FlyoutContent,
        anchor: PxRect,
        room: (f64, f64),
    ) {
        if crate::menu::showing() || crate::preview::showing() {
            debug!("tooltip: not while a menu or previews are open");
            return;
        }
        if self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.anchor == Anchor::Pointer)
        {
            return;
        }
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let center = (
            dock.window.left + anchor.x + anchor.width / 2,
            dock.window.top + anchor.y + anchor.height / 2,
        );
        let room = place(
            dock.edge,
            dock.glass,
            dock.monitor,
            center,
            room,
            dock.scale,
        );
        self.open(key, Anchor::Beside(center), content, room, dock.scale);
        debug!(seq = self.seq, "tooltip: asked for");
    }

    /// The dragged app's tile by the pointer: shown the first time, moved
    /// with the pointer after.
    fn ghost(&mut self, key: String) {
        if let Some(shown) = self
            .shown
            .as_ref()
            .filter(|shown| shown.anchor == Anchor::Pointer && shown.key == key)
        {
            if let Some(size) = shown.size {
                let Some(dock) = crate::dock::geometry() else {
                    return;
                };
                let rect = ghost_at(popup::pointer(), size, dock.scale);
                if let Err(err) = popup::place(self.hwnd, rect) {
                    warn!(%err, "drag: could not move the dragged icon");
                }
            }
            return;
        }
        let app = APPS
            .lock()
            .ok()
            .and_then(|apps| apps.iter().find(|app| app.key == key).cloned());
        let Some(app) = app else {
            return;
        };
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let icon = ICONS.lock().ok().and_then(|icons| {
            icons
                .iter()
                .find(|icon| icon.key == key)
                .map(|icon| icon.url.clone())
        });
        let room = ghost_at(
            popup::pointer(),
            (
                to_px(GHOST_ROOM_DIP.0, dock.scale),
                to_px(GHOST_ROOM_DIP.1, dock.scale),
            ),
            dock.scale,
        );
        let content = FlyoutContent::Ghost {
            name: app.name,
            icon,
        };
        self.open(key, Anchor::Pointer, content, room, dock.scale);
        info!("drag: off the dock, the icon follows the pointer");
    }

    fn drag_ended(&mut self) {
        if self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.anchor == Anchor::Pointer)
        {
            self.hide();
        }
    }

    /// Reads what is behind `room` for the look, then puts `content` on
    /// screen there, clipped to one clear pixel, and tells the UI to lay it
    /// out. `room` holds what is shown, centred the same way, so the look
    /// is read before the first layout and never redrawn.
    fn open(
        &mut self,
        key: String,
        anchor: Anchor,
        content: FlyoutContent,
        room: Rect,
        scale: f64,
    ) {
        // The window first: previews in it go (never an open menu).
        let Some(covered) = popups::claim(Role::Flyout) else {
            return;
        };
        self.look_behind(anchor, room, scale, covered);
        self.seq = self.seq.wrapping_add(1);
        let radius_dip = match content {
            FlyoutContent::InUse { .. } => IN_USE_RADIUS_DIP,
            _ => TOOLTIP_RADIUS_DIP,
        };
        set_shown(Some(FlyoutView {
            seq: self.seq,
            content,
            look: self.look,
        }));
        self.shown = Some(Shown {
            seq: self.seq,
            key,
            anchor,
            size: None,
            radius_dip,
        });
        popup::veil(self.hwnd);
        // Blur behind the tooltip; none behind the dragged tile.
        let blurred = anchor != Anchor::Pointer;
        if !blurred {
            popups::blur(false);
        }
        if let Err(err) = popup::place(self.hwnd, room) {
            warn!(%err, "flyout: could not place the window");
        }
        popup::show(self.hwnd);
        if blurred {
            popups::blur(true);
        }
        self.wait_for_drawn();
    }

    /// Hides what is shown if the UI doesn't lay it out in time.
    fn wait_for_drawn(&self) {
        let within = if self.painted {
            DRAWN_WITHIN
        } else {
            FIRST_DRAWN_WITHIN
        };
        let wait = u32::try_from(within.as_millis()).unwrap_or(150);
        // SAFETY: a timer on our own window; `give_up` stops it.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(
                Some(self.hwnd),
                GIVE_UP_TIMER,
                wait,
                Some(give_up),
            )
        };
    }

    /// The look for what opens at `room`, read with the window off the
    /// screen: what it shows now, and Windows' blur behind it (which covers
    /// its whole rectangle, veil or not), would be read as what is behind.
    /// `covered`: other popups just left the window.
    fn look_behind(&mut self, anchor: Anchor, room: Rect, scale: f64, covered: bool) {
        if self.shown.is_some() {
            self.shadow.hide();
            popup::hide(self.hwnd);
        }
        if self.shown.is_some() || covered {
            popup::settle();
        }
        let what = if anchor == Anchor::Pointer {
            "dragged icon"
        } else {
            "tooltip"
        };
        self.look = crate::tone::look_behind(room, scale, what);
    }

    fn reveal(&mut self, seq: u32, size_dip: (f64, f64)) {
        let Some((anchor, radius_dip)) = self
            .shown
            .as_ref()
            .filter(|shown| shown.seq == seq && shown.size.is_none())
            .map(|shown| (shown.anchor, shown.radius_dip))
        else {
            return;
        };
        self.painted = true;
        if !(size_dip.0.is_finite() && size_dip.1.is_finite()) {
            return;
        }
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let size = (to_px(size_dip.0, dock.scale), to_px(size_dip.1, dock.scale));
        let rect = match anchor {
            Anchor::Beside(center) => place(
                dock.edge,
                dock.glass,
                dock.monitor,
                center,
                size_dip,
                dock.scale,
            ),
            Anchor::Pointer => ghost_at(popup::pointer(), size, dock.scale),
        };
        popup::stop_soon(self.hwnd, GIVE_UP_TIMER);
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "flyout: could not place the window");
            return;
        }
        let (width, height) = (rect.width(), rect.height());
        match anchor {
            Anchor::Beside(center) => {
                popup::round(self.hwnd, width, height, to_px(radius_dip, dock.scale));
                self.shadow
                    .show(self.hwnd, rect, radius_dip, dock.scale, self.look.dark);
                debug!(
                    seq,
                    ?rect,
                    center_x = center.0,
                    center_y = center.1,
                    "tooltip: shown"
                );
            }
            Anchor::Pointer => {
                popup::unclip(self.hwnd);
                debug!(seq, ?rect, "drag: the dragged icon shown by the pointer");
            }
        }
        if let Some(shown) = self.shown.as_mut() {
            shown.size = Some((width, height));
        }
    }

    fn hide(&mut self) {
        if self.shown.take().is_none() {
            return;
        }
        popup::stop_soon(self.hwnd, GIVE_UP_TIMER);
        self.shadow.hide();
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        popups::release(Role::Flyout);
        set_shown(None);
        debug!("flyout: hidden");
    }
}
