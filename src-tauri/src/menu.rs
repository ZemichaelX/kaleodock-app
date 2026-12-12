//! The dock's menus (Figma "App menu" 464:27614): a Clear glass card in a
//! web view of its own (label "menu"), made a second after the dock is on
//! screen and kept hidden until used.
//!
//! A menu opens centred over the icon it belongs to, beside the dock, and
//! takes the keyboard while it is open, as the taskbar's menus do. It
//! closes on a choice, Esc, a click anywhere else (it loses the keyboard,
//! or the dock reports a press), a right-click on the same app, the dock's
//! shortcut, or when its app stops running. Closing without a choice gives
//! the keyboard back: to the dock if the menu was opened from the keyboard,
//! else to the window that had it (`docs/dock-behaviour.md`).
//!
//! It is shown in two steps so a stale frame never flashes: the window is
//! put on screen clipped to one clear pixel, the UI paints the menu and
//! answers `menu_drawn`, and only then is the card revealed. If the answer
//! never comes the card is revealed anyway a moment later.
//!
//! Everything here runs on the main thread, where the window lives.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use kaleo_core::appbar::Rect;
use kaleo_core::flyout::place;
use kaleo_core::menu::{Part, RADIUS_DIP, WIDTH_DIP, height_dip};
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{GlassLook, MenuChanged, MenuIcon, MenuItem, MenuSection, MenuView, PxRect};

pub const LABEL: &str = "menu";
/// The longest the card waits for the UI to paint a menu.
const DRAWN_WITHIN: Duration = Duration::from_millis(150);
/// The same before the UI has painted its first menu: the page may still
/// be loading.
const FIRST_DRAWN_WITHIN: Duration = Duration::from_secs(1);
/// Timer ids on the menu's window ("KDMC", "KDMR").
const CLOSE_TIMER: usize = 0x4B44_4D43;
const REVEAL_TIMER: usize = 0x4B44_4D52;
const COPY_DIAGNOSTICS: u32 = 1;
const QUIT: u32 = 2;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of the menu on screen, for `current` to read from any thread.
static SHOWN: Mutex<Option<MenuView>> = Mutex::new(None);

/// What to do with the choice: `Some(id)`, or `None` when the menu closed
/// without one.
pub type Chosen = Box<dyn FnOnce(Option<u32>) + Send>;

/// What a menu belongs to, for toggling and closing it with its app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    App(String),
    Dock,
}

struct Open {
    seq: u32,
    owner: Owner,
    rect: Rect,
    radius: i32,
    scale: f64,
    look: GlassLook,
    keyboard: bool,
    chosen: Option<Chosen>,
    revealed: bool,
}

struct Menus {
    hwnd: HWND,
    seq: u32,
    open: Option<Open>,
    /// The UI has painted a menu: its page is loaded.
    painted: bool,
    shadow: SurfaceShadow,
}

thread_local! {
    static MENUS: RefCell<Option<Menus>> = const { RefCell::new(None) };
    static ASKED: RefCell<Option<Asked>> = const { RefCell::new(None) };
}

fn with_menus(f: impl FnOnce(&mut Menus)) {
    MENUS.with(|cell| {
        if let Ok(mut menus) = cell.try_borrow_mut()
            && let Some(menus) = menus.as_mut()
        {
            f(menus);
        }
    });
}

fn on_main(f: impl FnOnce(&mut Menus) + Send + 'static) {
    if let Some(app) = APP.get() {
        let _ = app.run_on_main_thread(move || with_menus(f));
    }
}

/// From now on menus can be made and shown.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// A menu asked for before its window was made: shown once it is.
struct Asked {
    owner: Owner,
    sections: Vec<MenuSection>,
    anchor: Anchor,
    keyboard: bool,
    chosen: Chosen,
}

/// Makes the menu window (hidden), right after the previews' window and in
/// the same main-thread task (`preview::create_later`), a second after the
/// dock is on screen, so start-up never waits for it. Then shows a menu
/// asked for meanwhile. Main thread.
pub fn create(app: &AppHandle) {
    if app.get_webview_window(LABEL).is_some() {
        return;
    }
    let built =
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html?view=menu".into()))
            .title("Kaleo Dock menu")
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
            warn!(%err, "menus not available");
            return;
        }
    };
    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(err) => {
            warn!(%err, "menus not available");
            return;
        }
    };
    popup::make_popup(hwnd);
    if !crate::dock::popup_blur(hwnd) {
        warn!("no blur behind the menus");
    }
    if !popup::watch_deactivate(hwnd, on_deactivate) {
        warn!("menus can't tell when they lose the keyboard");
    }
    crate::memory::match_level(app, &window);
    MENUS.with(|cell| {
        if let Ok(mut menus) = cell.try_borrow_mut() {
            *menus = Some(Menus {
                hwnd,
                seq: 0,
                open: None,
                painted: false,
                shadow: SurfaceShadow::default(),
            });
        }
    });
    info!("menus ready");
    let asked = ASKED.with(|cell| cell.borrow_mut().take());
    if let Some(asked) = asked {
        with_menus(|menus| {
            menus.open(
                asked.owner,
                asked.sections,
                asked.anchor,
                asked.keyboard,
                asked.chosen,
            );
        });
    }
}

/// A menu is open. Main thread.
pub fn showing() -> bool {
    let mut on = false;
    with_menus(|menus| on = menus.open.is_some());
    on
}

/// What the menu's UI shows now.
pub fn current() -> Option<MenuView> {
    SHOWN.lock().ok().and_then(|shown| shown.clone())
}

fn set_shown(view: Option<MenuView>) {
    if let Ok(mut shown) = SHOWN.lock() {
        shown.clone_from(&view);
    }
    if let Some(app) = APP.get()
        && let Err(err) = MenuChanged(view).emit_to(app, LABEL)
    {
        warn!(%err, "the menu's UI was not told");
    }
}

/// Where a menu opens from.
#[derive(Debug, Clone, Copy)]
pub enum Anchor {
    /// An app's slot in the dock window (physical pixels from its top left).
    Slot(PxRect),
    /// Where the pointer is now (a right-click on the empty glass).
    Pointer,
}

/// Opens a menu of `sections` beside the dock and hands the choice to
/// `chosen`. A second right-click on the app whose menu is open closes it.
pub fn open(
    owner: Owner,
    sections: Vec<MenuSection>,
    anchor: Anchor,
    keyboard: bool,
    chosen: Chosen,
) {
    let Some(app) = APP.get() else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        let made = MENUS.with(|cell| cell.try_borrow().is_ok_and(|menus| menus.is_some()));
        if made {
            with_menus(|menus| menus.open(owner, sections, anchor, keyboard, chosen));
        } else {
            // In the first second: shown once the window is made. Never
            // made here, inside another task (see `create`).
            debug!("menus: asked for before the window was made");
            let asked = Asked {
                owner,
                sections,
                anchor,
                keyboard,
                chosen,
            };
            ASKED.with(|cell| *cell.borrow_mut() = Some(asked));
        }
    });
}

/// The UI painted menu `seq`: reveal the card and give it the keyboard.
pub fn drawn(seq: u32) {
    on_main(move |menus| {
        menus.painted = true;
        menus.reveal(seq);
    });
}

/// The UI's answer: an item chosen, or `None` (Esc).
pub fn choose(seq: u32, id: Option<u32>) {
    on_main(move |menus| {
        if menus.open.as_ref().is_some_and(|open| open.seq == seq) {
            menus.close(id);
        }
    });
}

/// A press on the dock (not a right-click): an open menu closes, as the
/// taskbar's does. Main thread (an IPC command).
pub fn dock_pressed() {
    with_menus(|menus| {
        if menus.open.is_some() {
            debug!("menus: closed by a press on the dock");
            menus.close(None);
        }
    });
}

/// Closes any open menu without a choice (the dock's shortcut). Main
/// thread.
pub fn close_now() {
    with_menus(|menus| {
        if menus.open.is_some() {
            menus.close(None);
        }
    });
}

/// The apps changed: an app's menu closes once the app is gone.
pub fn apps_changed(keys: Vec<String>) {
    on_main(move |menus| {
        let gone = menus
            .open
            .as_ref()
            .is_some_and(|open| matches!(&open.owner, Owner::App(key) if !keys.contains(key)));
        if gone {
            debug!("menus: its app is gone");
            menus.close(None);
        }
    });
}

/// The menu's window lost the keyboard: something else was clicked.
fn on_deactivate(hwnd: HWND) {
    // Closed from the message loop, not from inside the activation change.
    popup::run_soon(hwnd, CLOSE_TIMER, Some(close_soon));
}

unsafe extern "system" fn close_soon(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_menus(|menus| {
        if menus.open.as_ref().is_some_and(|open| open.revealed) {
            debug!("menus: lost the keyboard");
            menus.close(None);
        }
    });
}

unsafe extern "system" fn reveal_late(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_menus(|menus| {
        if let Some(seq) = menus
            .open
            .as_ref()
            .filter(|open| !open.revealed)
            .map(|open| open.seq)
        {
            debug!("menus: revealed before the UI answered");
            menus.reveal(seq);
        }
    });
}

impl Menus {
    fn open(
        &mut self,
        owner: Owner,
        sections: Vec<MenuSection>,
        anchor: Anchor,
        keyboard: bool,
        chosen: Chosen,
    ) {
        // Something of ours on screen goes first; what is behind the menu
        // is read once the desktop is drawn without it.
        let covered =
            self.open.is_some() || crate::preview::showing() || crate::flyout::current().is_some();
        if let Some(open) = &self.open {
            if open.owner == owner && !keyboard {
                debug!("menus: closed by a second right-click");
                self.close(None);
                return;
            }
            // Another app's menu: this one goes without giving the
            // keyboard back.
            self.hide();
        }
        crate::preview::hide_now();
        crate::flyout::hide_now();
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let center = match anchor {
            Anchor::Slot(slot) => (
                dock.window.left + slot.x + slot.width / 2,
                dock.window.top + slot.y + slot.height / 2,
            ),
            Anchor::Pointer => {
                let (x, y) = popup::pointer();
                (
                    x.clamp(dock.glass.left, dock.glass.right),
                    y.clamp(dock.glass.top, dock.glass.bottom),
                )
            }
        };
        let parts: Vec<Part> = sections
            .iter()
            .map(|section| Part {
                heading: section.heading.is_some(),
                rows: section.items.len(),
            })
            .collect();
        let size = (WIDTH_DIP, height_dip(&parts));
        let rect = place(
            dock.edge,
            dock.glass,
            dock.monitor,
            center,
            size,
            dock.scale,
        );
        let radius = kaleo_core::appbar::to_px(RADIUS_DIP, dock.scale);
        if covered {
            popup::settle();
        }
        let look = crate::tone::look_behind(rect, dock.scale, "menu");
        self.seq = self.seq.wrapping_add(1);
        let sections: Vec<MenuSection> = sections
            .into_iter()
            .filter(|section| !section.items.is_empty())
            .collect();
        let view = MenuView {
            seq: self.seq,
            sections,
            keyboard,
            solid: !kaleo_core::win::theme::transparency_on(),
            look,
        };
        set_shown(Some(view));
        self.open = Some(Open {
            seq: self.seq,
            owner,
            rect,
            radius,
            scale: dock.scale,
            look,
            keyboard,
            chosen: Some(chosen),
            revealed: false,
        });
        popup::veil(self.hwnd);
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "menus: could not place the menu");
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
        debug!(seq = self.seq, ?rect, keyboard, "menus: opened");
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
            open.radius,
        );
        self.shadow
            .show(self.hwnd, open.rect, RADIUS_DIP, open.scale, open.look.dark);
        let active = popup::take_foreground(self.hwnd);
        if !active {
            warn!("menus: Windows kept the keyboard elsewhere");
        }
        if let Some(app) = APP.get()
            && let Some(window) = app.get_webview_window(LABEL)
        {
            let webview: &tauri::Webview = window.as_ref();
            if let Err(err) = webview.set_focus() {
                warn!(%err, "menus: the menu could not take the keyboard");
            }
        }
        debug!(seq, active, "menus: revealed");
    }

    /// Takes the menu off the screen without giving the keyboard back.
    fn hide(&mut self) -> Option<Open> {
        let open = self.open.take()?;
        self.shadow.hide();
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        set_shown(None);
        Some(open)
    }

    fn close(&mut self, choice: Option<u32>) {
        let Some(mut open) = self.hide() else {
            return;
        };
        info!(choice, keyboard = open.keyboard, "menus: closed");
        if open.keyboard {
            crate::shortcut::refocus_dock();
        } else {
            crate::apps::return_keyboard();
        }
        if let Some(chosen) = open.chosen.take() {
            chosen(choice);
        }
    }
}

/// The dock's own menu (right-click on the empty glass or on Start).
pub fn open_dock_menu(app: &AppHandle, keyboard: bool) {
    let sections = vec![MenuSection {
        heading: None,
        items: vec![
            MenuItem {
                id: COPY_DIAGNOSTICS,
                label: "Copy diagnostics".into(),
                icon: MenuIcon::Document,
                hint: None,
            },
            MenuItem {
                id: QUIT,
                label: "Quit Kaleo Dock".into(),
                icon: MenuIcon::Dismiss,
                hint: None,
            },
        ],
    }];
    let handle = app.clone();
    open(
        Owner::Dock,
        sections,
        Anchor::Pointer,
        keyboard,
        Box::new(move |chosen| match chosen {
            Some(COPY_DIAGNOSTICS) => crate::diagnostics::copy_to_clipboard(&handle),
            Some(QUIT) => {
                info!("quit from the menu");
                crate::quit(&handle);
            }
            _ => {}
        }),
    );
}
