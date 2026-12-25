//! One web view for every popup: the menus, the tray's panels, the window
//! previews, the tooltip and an app dragged off the dock (label "popup"). They are never
//! on screen together, so one window serves them all, each in turn. One web
//! view instead of three saves what each costs while it waits: its page,
//! its share of the renderer and its surfaces in the GPU process.
//!
//! Each popup keeps its own logic (`menu`, `preview`, `flyout`) and takes
//! the window before it shows ([`claim`]): whatever had it goes first. A
//! menu always gets it, and a panel takes it from anything but a menu.
//! Previews and tooltips wait while a menu or a panel is open, as the
//! taskbar's do. The window takes the name of what holds it ("Kaleo Dock
//! menu", "Kaleo Dock Control Center" or "Kaleo Dock clock", "Kaleo Dock
//! previews", "Kaleo Dock tooltip"), which is what Narrator reads.
//!
//! Made a second after the dock is on screen (`preview::create_later`) and
//! kept hidden until used. Windows' blur behind it is made as the first popup
//! that has one is on screen, behind its veil: made while the window was
//! still hidden, it came out black on some PCs (KD-343), and `popup_blur`
//! looks whether it is one. Everything here runs on the main thread.

use std::cell::{Cell, RefCell};

use kaleo_core::win::popup;
use tauri::AppHandle;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
use windows::core::HSTRING;

pub const LABEL: &str = "popup";

/// What holds the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Menu,
    /// The Control Center.
    Panel,
    Previews,
    /// The tooltip, or an app dragged off the dock.
    Flyout,
    /// Kaleo's Alt+Tab.
    Switcher,
}

impl Role {
    const fn title(self) -> &'static str {
        match self {
            Self::Menu => "Kaleo Dock menu",
            Self::Panel => "Kaleo Dock Control Center",
            Self::Previews => "Kaleo Dock previews",
            Self::Flyout => "Kaleo Dock tooltip",
            Self::Switcher => "Kaleo Dock switcher",
        }
    }
}

#[derive(Clone, Copy)]
struct Host {
    hwnd: HWND,
    owner: Option<Role>,
    /// The popup showing wants Windows' blur behind it (menus, previews,
    /// the tooltip) or not (the dragged tile).
    wanted: bool,
    /// Windows blurs what is behind the window: wanted, and only while
    /// transparency effects are on (solid surfaces cover it anyway).
    blurred: bool,
    /// The blur was made once: it can be put back at any time.
    made: bool,
}

thread_local! {
    static HOST: Cell<Option<Host>> = const { Cell::new(None) };
    static APP: RefCell<Option<AppHandle>> = const { RefCell::new(None) };
}

/// Makes the window (hidden), once. Returns it, or `None` if WebView2
/// refused. Main thread, never inside another web view's creation.
pub fn create(app: &AppHandle) -> Option<HWND> {
    if let Some(host) = HOST.get() {
        return Some(host.hwnd);
    }
    let built = crate::surfaces::build(crate::surfaces::builder(
        app,
        LABEL,
        "index.html?view=popup",
        "Kaleo Dock popup",
    ));
    let (window, hwnd) = match built {
        Ok(built) => built,
        Err(err) => {
            warn!(%err, "popups not available");
            return None;
        }
    };
    if !popup::watch_deactivate(hwnd, on_deactivate) {
        warn!("menus and panels can't tell when they lose the keyboard");
    }
    crate::memory::match_level(app, &window);
    HOST.set(Some(Host {
        hwnd,
        owner: None,
        wanted: true,
        blurred: false,
        made: false,
    }));
    APP.set(Some(app.clone()));
    info!("popups ready");
    Some(hwnd)
}

/// The popups' window, once made.
pub fn window() -> Option<HWND> {
    HOST.get().map(|host| host.hwnd)
}

/// The window lost the keyboard: an open menu or panel closes (only they
/// take it).
fn on_deactivate(hwnd: HWND) {
    crate::menu::on_deactivate(hwnd);
    crate::panel::on_deactivate(hwnd);
}

/// `role` takes the window. Whatever held it goes first: `Some(true)`
/// means something of ours was on screen, so a caller about to read what
/// is behind waits a frame (`popup::settle`). `None`: refused, a menu is
/// open (only a menu takes the window from a menu), or a panel is and
/// `role` is previews or a tooltip.
pub fn claim(role: Role) -> Option<bool> {
    let host = HOST.get()?;
    let covered = match host.owner {
        Some(owner) if owner == role => false,
        Some(Role::Menu) if role != Role::Menu => {
            debug!(?role, "popups: not while a menu is open");
            return None;
        }
        Some(Role::Panel) if matches!(role, Role::Previews | Role::Flyout) => {
            debug!(?role, "popups: not while a panel is open");
            return None;
        }
        Some(owner) => {
            debug!(from = ?owner, to = ?role, "popups: the window changes hands");
            hide_now(owner);
            true
        }
        None => false,
    };
    if let Some(mut host) = HOST.get() {
        if host.owner != Some(role) {
            // SAFETY: our own window; the title outlives the call.
            if let Err(err) = unsafe { SetWindowTextW(host.hwnd, &HSTRING::from(role.title())) } {
                warn!(%err, "popups: could not name the window");
            }
        }
        host.owner = Some(role);
        HOST.set(Some(host));
    }
    Some(covered)
}

/// Names the window for what `role` shows now, where one role shows more
/// than one thing (a panel: the Control Center or the clock). Does nothing
/// if another role holds it.
pub fn rename(role: Role, title: &str) {
    if let Some(host) = HOST.get()
        && host.owner == Some(role)
    {
        // SAFETY: our own window; the title outlives the call.
        if let Err(err) = unsafe { SetWindowTextW(host.hwnd, &HSTRING::from(title)) } {
            warn!(%err, "popups: could not name the window");
        }
    }
}

/// `role` is off the screen: the window is free. Does nothing if another
/// role holds it.
pub fn release(role: Role) {
    if let Some(mut host) = HOST.get()
        && host.owner == Some(role)
    {
        host.owner = None;
        HOST.set(Some(host));
        crate::popup_blur::forget(host.hwnd);
    }
}

/// Windows' blur behind the window on or off for the popup about to
/// show, changed only when it differs. Never while transparency effects
/// are off. Call with the window veiled, and for the blur on also shown
/// (`popup::show`): the first time it is made only on screen.
pub fn blur(wanted: bool) {
    let Some(mut host) = HOST.get() else {
        return;
    };
    host.wanted = wanted;
    HOST.set(Some(host));
    apply_blur(wanted && !crate::solid::is_solid());
    if HOST.get().is_some_and(|host| host.blurred) {
        APP.with_borrow(|app| {
            if let Some(app) = app {
                crate::popup_blur::ask(app, host.hwnd);
            }
        });
    } else {
        crate::popup_blur::wait(host.hwnd);
    }
}

/// Transparency effects were switched, or the blur turned out to stay
/// black: the blur follows at once, even
/// under a popup that is showing (its page turns solid or back to glass in
/// the same moment).
pub fn effects_changed() {
    if let Some(host) = HOST.get() {
        apply_blur(host.wanted && !crate::solid::is_solid());
    }
}

fn apply_blur(on: bool) {
    let Some(mut host) = HOST.get() else {
        return;
    };
    let on = on && !crate::popup_blur::stays_black();
    if host.blurred == on {
        return;
    }
    if on && !host.made {
        if !popup::is_shown(host.hwnd) {
            // The next popup makes it, once it is on screen.
            return;
        }
        // On the screen for a frame, veiled, as Settings is by then.
        popup::settle();
        host.made = true;
    }
    let done = if on {
        crate::dock::popup_blur(host.hwnd)
    } else {
        popup::no_blur(host.hwnd)
    };
    if !done {
        warn!(on, "popups: Windows refused to change the blur");
    }
    host.blurred = on;
    HOST.set(Some(host));
}

fn hide_now(role: Role) {
    match role {
        Role::Menu => crate::menu::close_now(),
        Role::Panel => crate::panel::hide_now(),
        Role::Previews => crate::preview::hide_now(),
        Role::Flyout => crate::flyout::hide_now(),
        Role::Switcher => crate::switcher::close_now(),
    }
    // In case the popup had already let go of its state.
    release(role);
}
