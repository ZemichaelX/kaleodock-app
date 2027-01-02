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
use std::rc::Rc;
use std::time::{Duration, Instant};

use kaleo_core::flyout::{InFront, Unheld, unheld};
use kaleo_core::win::handoff::{self, Took};
use kaleo_core::win::popup;
use tauri::{AppHandle, Manager};
use tracing::{debug, info, warn};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{SetWindowTextW, WindowFromPoint};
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

/// A menu or a panel shows and Windows kept the keyboard elsewhere: what was
/// in front then.
struct Without {
    app: AppHandle,
    wanted: Rc<dyn Fn() -> bool>,
    then: InFront<isize>,
    since: Instant,
    /// The keyboard was asked for once more.
    again: bool,
}

thread_local! {
    static WITHOUT: RefCell<Option<Without>> = const { RefCell::new(None) };
}

/// The timer that looks after it ("KDPU"), and how often: only ever while
/// one shows without the keyboard.
const WITHOUT_TIMER: usize = 0x4B44_5055;
const WITHOUT_EVERY: Duration = Duration::from_millis(50);

fn in_front() -> InFront<isize> {
    let front = popup::top_of(popup::front());
    InFront {
        window: (!front.is_invalid()).then_some(front.0 as isize),
        start: kaleo_core::win::apps::is_start_or_search(front),
    }
}

/// A mouse button is down, or went down since this was last asked, and the
/// pointer is on neither the popup nor the dock (which says so itself).
fn pressed_elsewhere(hwnd: HWND) -> bool {
    // Every button is asked: each one's "since" starts anew with the asking.
    let mut pressed = false;
    for button in [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON] {
        // SAFETY: a plain read of one key's state.
        pressed |= unsafe { GetAsyncKeyState(i32::from(button.0)) } != 0;
    }
    if !pressed {
        return false;
    }
    let (x, y) = popup::pointer();
    // SAFETY: a plain query.
    let at = popup::top_of(unsafe { WindowFromPoint(POINT { x, y }) });
    at != hwnd && Some(at) != crate::dock::hwnd()
}

/// Windows refused the keyboard: losing it can't close the popup, so it is
/// watched until it has it or the user goes on elsewhere.
fn watch_without(
    app: &AppHandle,
    hwnd: HWND,
    wanted: Rc<dyn Fn() -> bool>,
    then: InFront<isize>,
    again: bool,
) {
    // The press that opened it is no press elsewhere.
    let _ = pressed_elsewhere(hwnd);
    WITHOUT.with(|cell| {
        *cell.borrow_mut() = Some(Without {
            app: app.clone(),
            wanted,
            then,
            since: Instant::now(),
            again,
        });
    });
    popup::run_after(hwnd, WITHOUT_TIMER, WITHOUT_EVERY, Some(look_without));
}

unsafe extern "system" fn look_without(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    let stop = || popup::stop_soon(hwnd, id);
    // Out of the cell: what runs here may open or close a popup.
    let Some(without) = WITHOUT.with(|cell| cell.borrow_mut().take()) else {
        stop();
        return;
    };
    let now = in_front();
    if !(without.wanted)() || now.window == Some(hwnd.0 as isize) {
        stop();
        return;
    }
    match unheld(
        &without.then,
        &now,
        pressed_elsewhere(hwnd),
        without.since.elapsed(),
    ) {
        Unheld::Wait => WITHOUT.with(|cell| *cell.borrow_mut() = Some(without)),
        Unheld::Again if !without.again => {
            stop();
            debug!("popups: what kept the keyboard is gone; asked for once more");
            hand_over(&without.app, hwnd, without.wanted, true, Box::new(|_| ()));
        }
        Unheld::Again => {
            // Refused twice: from here on as with any other window.
            let then = now;
            WITHOUT.with(|cell| *cell.borrow_mut() = Some(Without { then, ..without }));
        }
        Unheld::Close => {
            stop();
            info!("popups: closed, it never had the keyboard and the user went on");
            on_deactivate(hwnd);
        }
    }
}

/// Gives the window, and the page in it, the keyboard, for the menu or the
/// panel that is on screen now. It never holds the UI thread: the page is
/// asked first and gets the keyboard once it answers, a millisecond or two
/// later, or once it is done drawing (`kaleo_core::win::handoff`). `wanted`
/// says whether what asked is still open.
pub fn take_keyboard(
    app: &AppHandle,
    hwnd: HWND,
    wanted: impl Fn() -> bool + 'static,
    done: impl FnOnce(Took) + 'static,
) {
    hand_over(app, hwnd, Rc::new(wanted), false, Box::new(done));
}

fn hand_over(
    app: &AppHandle,
    hwnd: HWND,
    wanted: Rc<dyn Fn() -> bool>,
    again: bool,
    done: Box<dyn FnOnce(Took)>,
) {
    let app = app.clone();
    let still = Rc::clone(&wanted);
    let then = in_front();
    handoff::take(
        hwnd,
        Box::new(move || still()),
        Box::new(move |mut took| {
            // The window had the keyboard already, or Windows gave it to
            // nobody: the page is given the focus by itself.
            if !took.page_has_it {
                let started = Instant::now();
                focus_page(&app);
                took.held = took.held.max(started.elapsed());
            }
            if !took.agreed && wanted() {
                watch_without(&app, hwnd, wanted, then, again);
            }
            done(took);
        }),
    );
}

fn focus_page(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let webview: &tauri::Webview = window.as_ref();
        if let Err(err) = webview.set_focus() {
            warn!(%err, "popups: the page could not take the keyboard");
        }
    }
}

/// `time` in whole milliseconds, for a log line.
pub fn ms(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// The same for a log line in which -1 is "never".
pub fn whole_ms(time: Duration) -> i64 {
    i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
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

/// A menu, a panel, search, previews, a tooltip or the switcher is on
/// screen. Main thread.
pub fn open() -> bool {
    HOST.get().is_some_and(|host| popup::is_shown(host.hwnd))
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

/// Every glass was let go of (`backdrop::start_over`): the next popup makes
/// its own, once it is on screen.
pub fn glass_gone() {
    if let Some(mut host) = HOST.get() {
        host.made = false;
        host.blurred = false;
        HOST.set(Some(host));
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
