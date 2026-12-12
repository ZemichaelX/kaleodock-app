//! What the dock shows beside or above it without taking focus, in a web
//! view of its own (label "flyout"), made a second after the dock is on
//! screen and kept hidden until used:
//!
//! - The tooltip (Figma "Dock tooltip" 682:56978, rules 683:69688): an
//!   app's name, and its window count with 2 or more, beside its icon, or
//!   "Start" by the Start button. The dock asks for it after the pointer
//!   rests for 400 ms and no previews open; it goes as soon as the pointer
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
//! Just before the reveal, with the window still veiled, what is behind
//! the place it goes is read once (`tone::look_behind`): its tone, and
//! glass/guard on a mixed patch. If that differs from the look it was laid
//! out in, the UI lays it out again in the new look first. A dragged tile
//! keeps the look read where it first showed: read again while it is on
//! screen, it would read itself.
//!
//! Everything here runs on the main thread, where the window lives.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::flyout::{TOOLTIP_RADIUS_DIP, ghost_at, place};
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{APPS, FlyoutChanged, FlyoutContent, FlyoutView, GlassLook, ICONS, PxRect};

pub const LABEL: &str = "flyout";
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
/// The key the dock asks the Start button's tooltip for.
pub const START_KEY: &str = "start";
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
    /// What is behind it was read, once, where it goes.
    looked: bool,
}

struct Flyout {
    hwnd: HWND,
    seq: u32,
    shown: Option<Shown>,
    /// The UI has laid something out: its page is loaded.
    painted: bool,
    /// Windows blurs what is behind the window (the tooltip), or not (the
    /// dragged tile).
    blurred: bool,
    /// The look of the last thing shown, which the next starts with: the
    /// next tooltip is mostly over the same.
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

/// Makes the tooltip's window (hidden), right after the menus' and in the
/// same main-thread task (`preview::create_later`). Main thread.
pub fn create(app: &AppHandle) {
    if app.get_webview_window(LABEL).is_some() {
        return;
    }
    let built =
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html?view=flyout".into()))
            .title("Kaleo Dock tooltip")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .visible(false)
            .theme(Some(crate::tone::window_theme()))
            .data_directory(crate::dock::webview_data_dir())
            .additional_browser_args(&crate::dock::browser_args())
            .build();
    let window = match built {
        Ok(window) => window,
        Err(err) => {
            warn!(%err, "tooltips not available");
            return;
        }
    };
    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(err) => {
            warn!(%err, "tooltips not available");
            return;
        }
    };
    popup::make_popup(hwnd);
    let blurred = crate::dock::popup_blur(hwnd);
    if !blurred {
        warn!("no blur behind the tooltip");
    }
    crate::memory::match_level(app, &window);
    FLYOUT.with(|cell| {
        if let Ok(mut flyout) = cell.try_borrow_mut() {
            *flyout = Some(Flyout {
                hwnd,
                seq: 0,
                shown: None,
                painted: false,
                blurred,
                look: GlassLook {
                    dark: crate::tone::current().is_dark(),
                    guard: false,
                },
                shadow: SurfaceShadow::default(),
            });
        }
    });
    info!("tooltips ready");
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
        && let Err(err) = FlyoutChanged(view).emit_to(app, LABEL)
    {
        warn!(%err, "the flyout's UI was not told");
    }
}

/// The pointer rested on `key`'s slot (`anchor`, in the dock window) and no
/// previews opened: its tooltip shows.
pub fn show_tooltip(key: String, anchor: PxRect) {
    on_main(move |flyout| flyout.show_tooltip(key, anchor));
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
        if flyout
            .shown
            .as_ref()
            .is_some_and(|shown| shown.key != START_KEY && !keys.contains(&shown.key))
        {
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
        let (name, windows) = if key == START_KEY {
            ("Start".to_owned(), 0)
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
            ROOM_DIP,
            dock.scale,
        );
        let content = FlyoutContent::Tooltip {
            name,
            windows: u32::try_from(windows).unwrap_or(u32::MAX),
        };
        self.open(key, Anchor::Beside(center), content, room);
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
        self.open(key, Anchor::Pointer, content, room);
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

    /// Puts `content` on screen at `room`, clipped to one clear pixel, and
    /// tells the UI to lay it out.
    fn open(&mut self, key: String, anchor: Anchor, content: FlyoutContent, room: Rect) {
        self.seq = self.seq.wrapping_add(1);
        set_shown(Some(FlyoutView {
            seq: self.seq,
            content,
            solid: !kaleo_core::win::theme::transparency_on(),
            look: self.look,
        }));
        self.shown = Some(Shown {
            seq: self.seq,
            key,
            anchor,
            size: None,
            looked: false,
        });
        popup::veil(self.hwnd);
        self.blur(anchor != Anchor::Pointer);
        if let Err(err) = popup::place(self.hwnd, room) {
            warn!(%err, "flyout: could not place the window");
        }
        popup::show(self.hwnd);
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

    /// Reads what is behind `rect`, once a show, while the window is still
    /// veiled. A look other than the one drawn is drawn again first (with a
    /// new `seq`): `true`, and the reveal waits for it. Windows' blur behind
    /// the window covers its whole rectangle, veil or not, so a blurred
    /// window is off the screen while it is read, or it would read itself.
    fn look_again(&mut self, rect: Rect, scale: f64) -> bool {
        let Some(shown) = self.shown.as_mut() else {
            return false;
        };
        shown.looked = true;
        let what = if shown.anchor == Anchor::Pointer {
            "dragged icon"
        } else {
            "tooltip"
        };
        if self.blurred {
            popup::hide(self.hwnd);
            popup::settle();
        }
        let look = crate::tone::look_behind(rect, scale, what);
        if self.blurred {
            popup::show(self.hwnd);
        }
        if look == self.look {
            return false;
        }
        let Some(mut view) = current() else {
            return false;
        };
        self.look = look;
        self.seq = self.seq.wrapping_add(1);
        shown.seq = self.seq;
        view.seq = self.seq;
        view.look = look;
        set_shown(Some(view));
        self.wait_for_drawn();
        debug!(seq = self.seq, "flyout: drawn again for what is behind it");
        true
    }

    fn reveal(&mut self, seq: u32, size_dip: (f64, f64)) {
        let Some((anchor, looked)) = self
            .shown
            .as_ref()
            .filter(|shown| shown.seq == seq && shown.size.is_none())
            .map(|shown| (shown.anchor, shown.looked))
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
        if !looked && self.look_again(rect, dock.scale) {
            return;
        }
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "flyout: could not place the window");
            return;
        }
        let (width, height) = (rect.width(), rect.height());
        match anchor {
            Anchor::Beside(center) => {
                popup::round(
                    self.hwnd,
                    width,
                    height,
                    to_px(TOOLTIP_RADIUS_DIP, dock.scale),
                );
                self.shadow.show(
                    self.hwnd,
                    rect,
                    TOOLTIP_RADIUS_DIP,
                    dock.scale,
                    self.look.dark,
                );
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
        set_shown(None);
        debug!("flyout: hidden");
    }

    /// Windows' blur behind the window on (the tooltip) or off (the
    /// dragged tile), changed only when it differs. The window is veiled.
    fn blur(&mut self, on: bool) {
        if self.blurred == on {
            return;
        }
        let done = if on {
            crate::dock::popup_blur(self.hwnd)
        } else {
            popup::no_blur(self.hwnd)
        };
        if !done {
            warn!(on, "flyout: Windows refused to change the blur");
        }
        self.blurred = on;
    }
}
