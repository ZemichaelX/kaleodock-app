//! The dock's tooltip (Figma "Dock tooltip" 682:56978, rules 683:69688): an
//! app's name, and its window count with 2 or more, in a small Clear glass
//! label beside its icon. It lives in a web view of its own (label
//! "flyout"), made a second after the dock is on screen and kept hidden
//! until used.
//!
//! The dock asks for it after the pointer rests on an app for 400 ms and no
//! previews open; it goes as soon as the pointer leaves or presses, and is
//! never shown while a menu or previews are open (`docs/dock-behaviour.md`).
//!
//! Its width follows the name, so it is shown in two steps: the window is
//! put on screen clipped to one clear pixel, the UI lays the label out and
//! answers `flyout_drawn` with its size, and only then is the window sized
//! to it, placed beside the dock ([`kaleo_core::flyout::place`]) and
//! revealed. If the answer never comes nothing is shown.
//!
//! Everything here runs on the main thread, where the window lives.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use kaleo_core::appbar::to_px;
use kaleo_core::flyout::{TOOLTIP_RADIUS_DIP, place};
use kaleo_core::win::popup;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{APPS, FlyoutChanged, FlyoutView, PxRect};

pub const LABEL: &str = "flyout";
/// The longest the window waits for the UI to lay a tooltip out.
const DRAWN_WITHIN: Duration = Duration::from_millis(150);
/// The same before the UI has laid out its first: the page may still be
/// loading.
const FIRST_DRAWN_WITHIN: Duration = Duration::from_secs(1);
/// Room for the label to lay out on one line before it is measured, in
/// DIP: its widest (`.tooltip`'s max-width) and its height.
const ROOM_DIP: (f64, f64) = (320.0, 32.0);
/// Timer id on the window ("KDFT").
const GIVE_UP_TIMER: usize = 0x4B44_4654;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of what the UI shows, for `current` to read from any thread.
static SHOWN: Mutex<Option<FlyoutView>> = Mutex::new(None);

struct Tip {
    seq: u32,
    key: String,
    /// The icon's centre on screen, in physical pixels.
    center: (i32, i32),
    revealed: bool,
}

struct Flyout {
    hwnd: HWND,
    seq: u32,
    tip: Option<Tip>,
    /// The UI has laid out a tooltip: its page is loaded.
    painted: bool,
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
    if !popup::blur_behind(hwnd) {
        warn!("no blur behind the tooltip; its tint keeps the name legible");
    }
    crate::memory::match_level(app, &window);
    FLYOUT.with(|cell| {
        if let Ok(mut flyout) = cell.try_borrow_mut() {
            *flyout = Some(Flyout {
                hwnd,
                seq: 0,
                tip: None,
                painted: false,
            });
        }
    });
    info!("tooltips ready");
}

/// What the tooltip's UI shows now.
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
        warn!(%err, "the tooltip's UI was not told");
    }
}

/// The pointer rested on `key`'s slot (`anchor`, in the dock window) and no
/// previews opened: its tooltip shows.
pub fn show_tooltip(key: String, anchor: PxRect) {
    on_main(move |flyout| flyout.show_tooltip(key, anchor));
}

/// The pointer left the app, or pressed: the tooltip goes.
pub fn hide_tooltip() {
    on_main(Flyout::hide);
}

/// Hides the tooltip now. Main thread: a menu or previews about to show
/// call it.
pub fn hide_now() {
    with_flyout(Flyout::hide);
}

/// The UI laid tooltip `seq` out at `width` x `height` DIP: it is sized,
/// placed and revealed.
pub fn drawn(seq: u32, width: f64, height: f64) {
    on_main(move |flyout| flyout.reveal(seq, (width, height)));
}

/// The apps changed: a tooltip goes once its app is gone.
pub fn apps_changed(keys: Vec<String>) {
    on_main(move |flyout| {
        if flyout
            .tip
            .as_ref()
            .is_some_and(|tip| !keys.contains(&tip.key))
        {
            debug!("tooltip: its app is gone");
            flyout.hide();
        }
    });
}

unsafe extern "system" fn give_up(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_flyout(|flyout| {
        if flyout.tip.as_ref().is_some_and(|tip| !tip.revealed) {
            debug!("tooltip: the UI never laid it out");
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
        let center = (
            dock.window.left + anchor.x + anchor.width / 2,
            dock.window.top + anchor.y + anchor.height / 2,
        );
        self.seq = self.seq.wrapping_add(1);
        set_shown(Some(FlyoutView {
            seq: self.seq,
            name: app.name,
            windows: u32::try_from(app.windows.len()).unwrap_or(u32::MAX),
            solid: !kaleo_core::win::theme::transparency_on(),
        }));
        self.tip = Some(Tip {
            seq: self.seq,
            key,
            center,
            revealed: false,
        });
        let room = place(
            dock.edge,
            dock.glass,
            dock.monitor,
            center,
            ROOM_DIP,
            dock.scale,
        );
        popup::veil(self.hwnd);
        if let Err(err) = popup::place(self.hwnd, room) {
            warn!(%err, "tooltip: could not place the window");
        }
        popup::show(self.hwnd);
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
        debug!(seq = self.seq, "tooltip: asked for");
    }

    fn reveal(&mut self, seq: u32, size_dip: (f64, f64)) {
        let Some(tip) = self
            .tip
            .as_mut()
            .filter(|tip| tip.seq == seq && !tip.revealed)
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
        let rect = place(
            dock.edge,
            dock.glass,
            dock.monitor,
            tip.center,
            size_dip,
            dock.scale,
        );
        popup::stop_soon(self.hwnd, GIVE_UP_TIMER);
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "tooltip: could not place the window");
            return;
        }
        popup::round(
            self.hwnd,
            rect.width(),
            rect.height(),
            to_px(TOOLTIP_RADIUS_DIP, dock.scale),
        );
        tip.revealed = true;
        debug!(
            seq,
            ?rect,
            center_x = tip.center.0,
            center_y = tip.center.1,
            "tooltip: shown"
        );
    }

    fn hide(&mut self) {
        if self.tip.take().is_none() {
            return;
        }
        popup::stop_soon(self.hwnd, GIVE_UP_TIMER);
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        set_shown(None);
        debug!("tooltip: hidden");
    }
}
