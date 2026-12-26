//! The dock's menus (Figma "App menu" 464:27614): a Clear glass card in the
//! popups' shared web view (`popups`), made a second after the dock is on
//! screen and kept hidden until used. A menu always gets that window:
//! previews or a tooltip on screen go first.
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
use std::time::{Duration, Instant};

use kaleo_core::appbar::Rect;
use kaleo_core::autohide::{Coming, OnTheWay};
use kaleo_core::flyout::place;
use kaleo_core::menu::{
    APP_WIDTH_DIP, Part, PutAway, RADIUS_DIP, WIDTH_DIP, area, fitted_height_dip, place_on_desk,
    room_dip,
};
use kaleo_core::settings::DockHide;
use kaleo_core::win::shadow::SurfaceShadow;
use kaleo_core::win::{monitor, popup};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{
    GlassLook, HiddenWidget, HiddenWidgetChoice, MenuApp, MenuChanged, MenuIcon, MenuItem,
    MenuSection, MenuView, MenuWidget, PanelOpener, PxRect,
};
use crate::popups::{self, Role};
use kaleo_core::widgets::WidgetSize;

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
const CLOCK_SECONDS: u32 = 3;
const DATE_AND_TIME: u32 = 4;
const WIDGET_S: u32 = 6;
const WIDGET_M: u32 = 7;
const WIDGET_L: u32 = 8;
const REMOVE_WIDGET: u32 = 9;
const PIN_WIDGET: u32 = 10;
const UNPIN_WIDGET: u32 = 11;
const LICENSE: u32 = 12;
const HIDE_DOCK: u32 = 13;
const ALT_TAB: u32 = 14;
const SETTINGS: u32 = 15;
const LIBRARY: u32 = 16;
const UPDATE: u32 = 17;
const SHOW_DESKTOP: u32 = 18;
const SCENES: u32 = 19;
const EDIT: u32 = 20;
const WIDGET_TO_DESKTOP: u32 = 21;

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
    /// The apps without room in the dock.
    MoreApps,
    /// The pinned widgets without room in the dock.
    MoreWidgets,
    Dock,
    Clock,
    Widget(u32),
}

/// What the rows of "More apps" and "More widgets" show besides their names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shown {
    pub apps: Vec<MenuApp>,
    pub widgets: Vec<MenuWidget>,
}

struct Open {
    seq: u32,
    owner: Owner,
    rect: Rect,
    /// Where it opens from, in physical pixels on the screen.
    center: (i32, i32),
    /// Of a widget on the desktop, not of something in the dock.
    on_desk: bool,
    radius: i32,
    scale: f64,
    look: GlassLook,
    keyboard: bool,
    chosen: Option<Chosen>,
    revealed: bool,
    /// When it was asked for, an app's once its jump list was read.
    opened: Instant,
}

struct Menus {
    hwnd: HWND,
    seq: u32,
    open: Option<Open>,
    away: PutAway<Chosen>,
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
    shown: Shown,
    anchor: Anchor,
    keyboard: bool,
    chosen: Chosen,
}

/// Takes the shared popup window for the menus (hidden), then shows a menu
/// asked for meanwhile. Main thread.
pub fn init(hwnd: HWND) {
    MENUS.with(|cell| {
        if let Ok(mut menus) = cell.try_borrow_mut() {
            *menus = Some(Menus {
                hwnd,
                seq: 0,
                open: None,
                away: PutAway::new(),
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
                asked.shown,
                asked.anchor,
                asked.keyboard,
                asked.chosen,
            );
        });
    }
}

/// The menus asked for and not open yet.
static ON_THE_WAY: OnTheWay = OnTheWay::new();

/// Holds the dock on screen until the menu asked for now is open, or won't
/// come ([`OnTheWay`]).
pub struct Asking(Option<Coming>);

/// A menu is asked for that takes a moment: keep the answer until [`open`]
/// has been called, or it is clear that no menu comes.
#[must_use]
pub fn asking() -> Asking {
    Asking(Some(ON_THE_WAY.begin()))
}

impl Drop for Asking {
    fn drop(&mut self) {
        let coming = self.0.take();
        // After the menu itself, which opens on the main thread too: in
        // between nothing would hold the dock.
        if let Some(app) = APP.get() {
            let _ = app.run_on_main_thread(move || drop(coming));
        }
    }
}

/// A menu is on its way.
pub fn coming() -> bool {
    ON_THE_WAY.any()
}

/// A menu is open. Main thread.
pub fn showing() -> bool {
    let mut on = false;
    with_menus(|menus| on = menus.open.is_some());
    on
}

/// Transparency effects went off with a menu open, or its blur stays black:
/// nothing shows through it now, so it takes the dock's tone, as a menu opened now would. Main
/// thread.
pub fn retone(look: GlassLook) {
    with_menus(|menus| {
        if let Some(open) = menus.open.as_mut() {
            open.look = look;
        }
    });
    if let Some(mut view) = current()
        && view.look != look
    {
        view.look = look;
        set_shown(Some(view));
    }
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
        && let Err(err) = MenuChanged(view).emit_to(app, popups::LABEL)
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
    /// A widget on the desktop, in physical pixels: at the pointer, or on
    /// the widget from the keyboard, within the room for widgets.
    Desk {
        widget: Rect,
        area: Rect,
        scale: f64,
    },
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
    open_with(owner, sections, Shown::default(), anchor, keyboard, chosen);
}

/// The "More apps" menu: a row each for `apps`, scrolling when they are
/// more than the room beside the dock. A second click on its button closes
/// it.
pub fn open_more_apps(
    items: Vec<MenuItem>,
    apps: Vec<MenuApp>,
    anchor: PxRect,
    keyboard: bool,
    chosen: Chosen,
) {
    let sections = more_sections(items);
    let shown = Shown {
        apps,
        ..Shown::default()
    };
    let anchor = Anchor::Slot(anchor);
    open_with(Owner::MoreApps, sections, shown, anchor, keyboard, chosen);
}

/// In "More widgets", a widget's row is its own id, and its menu this more.
const OWN_MENU: u32 = 1 << 31;

/// The menu of `widgets`, the pinned ones the dock has no room for, beside
/// their tile (`anchor`). It says what was chosen once it closes; a second
/// click on the tile closes it.
pub fn open_more_widgets(
    widgets: Vec<HiddenWidget>,
    anchor: PxRect,
    keyboard: bool,
    chosen: impl FnOnce(Option<HiddenWidgetChoice>) + Send + 'static,
) {
    if widgets.is_empty() {
        return;
    }
    let (items, shown) = widget_rows(widgets);
    open_with(
        Owner::MoreWidgets,
        more_sections(items),
        shown,
        Anchor::Slot(anchor),
        keyboard,
        Box::new(move |id| chosen(id.map(widget_choice))),
    );
}

/// The widgets without room changed, or what they say: their menu, if it is
/// open, follows, and closes once there are none.
pub fn refresh_more_widgets(widgets: Vec<HiddenWidget>) {
    on_main(move |menus| menus.refresh_more(&Owner::MoreWidgets, || widget_rows(widgets)));
}

fn widget_rows(widgets: Vec<HiddenWidget>) -> (Vec<MenuItem>, Shown) {
    let (items, widgets) = widgets
        .into_iter()
        .map(|widget| {
            let item = MenuItem {
                id: widget.id,
                label: widget.name,
                icon: MenuIcon::None,
                hint: None,
            };
            let row = MenuWidget {
                id: widget.id,
                icon: widget.icon,
                value: widget.value,
                menu: widget.id | OWN_MENU,
            };
            (item, row)
        })
        .unzip();
    let shown = Shown {
        widgets,
        ..Shown::default()
    };
    (items, shown)
}

fn widget_choice(chosen: u32) -> HiddenWidgetChoice {
    HiddenWidgetChoice {
        id: chosen & !OWN_MENU,
        menu: chosen & OWN_MENU != 0,
    }
}

fn more_sections(items: Vec<MenuItem>) -> Vec<MenuSection> {
    vec![MenuSection {
        heading: None,
        scrolls: true,
        items,
    }]
}

/// The apps, or which of them the dock has no room for, changed: "More
/// apps", if it is open, shows `rows` as they are now, and closes once
/// there are none.
pub fn refresh_more_apps(rows: fn() -> (Vec<MenuItem>, Vec<MenuApp>)) {
    on_main(move |menus| {
        menus.refresh_more(&Owner::MoreApps, || {
            let (items, apps) = rows();
            let shown = Shown {
                apps,
                ..Shown::default()
            };
            (items, shown)
        });
    });
}

/// How large a menu's card is, in DIP, with `room` DIP of height for it.
fn size_dip(owner: &Owner, sections: &[MenuSection], room: f64) -> (f64, f64) {
    let parts: Vec<Part> = sections
        .iter()
        .map(|section| Part {
            heading: section.heading.is_some(),
            rows: section.items.len(),
            scrolls: section.scrolls,
        })
        .collect();
    // An app's menu is wider, for its jump list (Figma 826:35045).
    let width = if matches!(owner, Owner::App(_)) {
        APP_WIDTH_DIP
    } else {
        WIDTH_DIP
    };
    (width, fitted_height_dip(&parts, room))
}

fn size_px(rect: Rect) -> (u32, u32) {
    (
        rect.width().max(0).unsigned_abs(),
        rect.height().max(0).unsigned_abs(),
    )
}

/// Where a menu's card goes, for the dock as it is now.
fn card(
    dock: &crate::dock::Geometry,
    owner: &Owner,
    sections: &[MenuSection],
    center: (i32, i32),
) -> Rect {
    let work = monitor::work_area(dock.monitor).unwrap_or(dock.monitor);
    let area = area(dock.edge, dock.monitor, work);
    let room = room_dip(dock.edge, dock.glass, area, dock.scale);
    let size = size_dip(owner, sections, room);
    place(dock.edge, dock.glass, area, center, size, dock.scale)
}

fn open_with(
    owner: Owner,
    sections: Vec<MenuSection>,
    shown: Shown,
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
            with_menus(|menus| menus.open(owner, sections, shown, anchor, keyboard, chosen));
        } else {
            // In the first second: shown once the window is made. Never
            // made here, inside another task (see `create`).
            debug!("menus: asked for before the window was made");
            let asked = Asked {
                owner,
                sections,
                shown,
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
        } else if let Some(chosen) = menus.away.answer(seq) {
            info!(choice = id, "menus: chosen just before it was put away");
            chosen(id);
        }
    });
}

/// A press on the dock (not a right-click): an open menu closes, as the
/// taskbar's does. Not "More apps" or "More widgets" for a press on the
/// button it opens from: the click that follows closes it. Main thread (an
/// IPC command).
pub fn dock_pressed(opener: Option<PanelOpener>) {
    let own = match opener {
        Some(PanelOpener::MoreApps) => Some(Owner::MoreApps),
        Some(PanelOpener::MoreWidgets) => Some(Owner::MoreWidgets),
        _ => None,
    };
    with_menus(|menus| {
        if menus
            .open
            .as_ref()
            .is_some_and(|open| Some(&open.owner) != own.as_ref())
        {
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

/// Closes the menu for a taskbar shortcut that sends the keyboard to the
/// dock, without giving the keyboard back: the give-back ran after the
/// shortcut and took the keyboard to the window it came from (CI: Win+T
/// from an open menu, 0 of 40).
pub fn close_for_keys() {
    with_menus(|menus| {
        if let Some(mut open) = menus.hide() {
            info!("menus: closed for a shortcut");
            if let Some(chosen) = open.chosen.take() {
                chosen(None);
            }
        }
    });
}

/// Another Scene is on: a menu open now is for an app or a widget that may
/// be gone. A click in it that is still on its way counts. Main thread.
pub fn put_away() {
    with_menus(Menus::put_away);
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
            menus.put_away();
        }
    });
}

/// The popups' window lost the keyboard: something else was clicked. Only
/// a menu takes the keyboard, so only an open menu closes.
pub fn on_deactivate(hwnd: HWND) {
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

/// Where a menu opens: its card, the middle of what it opened from, and the
/// scale there. `None` without a dock to open it from.
fn placed(
    anchor: Anchor,
    keyboard: bool,
    owner: &Owner,
    sections: &[MenuSection],
) -> Option<(Rect, (i32, i32), f64)> {
    let (dock, center) = match anchor {
        Anchor::Slot(slot) => {
            let dock = crate::dock::geometry()?;
            let center = (
                dock.window.left + slot.x + slot.width / 2,
                dock.window.top + slot.y + slot.height / 2,
            );
            (dock, center)
        }
        Anchor::Pointer => {
            let dock = crate::dock::geometry()?;
            let (x, y) = popup::pointer();
            let center = (
                x.clamp(dock.glass.left, dock.glass.right),
                y.clamp(dock.glass.top, dock.glass.bottom),
            );
            (dock, center)
        }
        Anchor::Desk {
            widget,
            area,
            scale,
        } => {
            let size = size_dip(owner, sections, f64::from(area.height()) / scale);
            let pointer = (!keyboard).then(popup::pointer);
            let rect = place_on_desk(widget, pointer, area, size, scale);
            return Some((rect, (rect.left, rect.top), scale));
        }
    };
    Some((card(&dock, owner, sections, center), center, dock.scale))
}

impl Menus {
    fn open(
        &mut self,
        owner: Owner,
        sections: Vec<MenuSection>,
        shown: Shown,
        anchor: Anchor,
        keyboard: bool,
        chosen: Chosen,
    ) {
        let opened = Instant::now();
        self.away.forget();
        // Something of ours on screen goes first; what is behind the menu
        // is read once the desktop is drawn without it.
        let mut covered = self.open.is_some();
        if let Some(open) = &self.open {
            if open.owner == owner && !keyboard {
                debug!("menus: closed by a second click on what opened it");
                self.close(None);
                return;
            }
            // Another app's menu: this one goes without giving the
            // keyboard back.
            self.hide();
        }
        // The previews or the tooltip in the window go.
        covered |= popups::claim(Role::Menu).unwrap_or(false);
        let on_desk = matches!(anchor, Anchor::Desk { .. });
        let Some((rect, center, scale)) = placed(anchor, keyboard, &owner, &sections) else {
            popups::release(Role::Menu);
            return;
        };
        let radius = kaleo_core::appbar::to_px(RADIUS_DIP, scale);
        if covered {
            popup::settle();
        }
        let look = crate::tone::look_behind(rect, scale, "menu");
        self.seq = self.seq.wrapping_add(1);
        let sections: Vec<MenuSection> = sections
            .into_iter()
            .filter(|section| !section.items.is_empty())
            .collect();
        let (width, height) = size_px(rect);
        let view = MenuView {
            seq: self.seq,
            width,
            height,
            sections,
            apps: shown.apps,
            widgets: shown.widgets,
            keyboard,
            look,
        };
        set_shown(Some(view));
        self.open = Some(Open {
            seq: self.seq,
            owner,
            rect,
            center,
            on_desk,
            radius,
            scale,
            look,
            keyboard,
            chosen: Some(chosen),
            revealed: false,
            opened,
        });
        popup::veil(self.hwnd);
        #[cfg(feature = "bench")]
        let rect = self.late_size(rect);
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "menus: could not place the menu");
        }
        popup::show(self.hwnd);
        popups::blur(true);
        let wait = u32::try_from(self.drawn_within().as_millis()).unwrap_or(150);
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

    /// The longest the menu that opens now waits for the UI to paint it.
    fn drawn_within(&self) -> Duration {
        let within = if self.painted {
            DRAWN_WITHIN
        } else {
            FIRST_DRAWN_WITHIN
        };
        #[cfg(feature = "bench")]
        let within = within + crate::bench::menu_late_size();
        within
    }

    /// With `menu-late-size`: the card's place in the size the window had
    /// before, and its own size once that time is over (KD-438).
    #[cfg(feature = "bench")]
    fn late_size(&self, rect: Rect) -> Rect {
        let late = crate::bench::menu_late_size();
        if late.is_zero() {
            return rect;
        }
        let seq = self.seq;
        std::thread::spawn(move || {
            std::thread::sleep(late);
            on_main(move |menus| {
                if let Some(open) = menus.open.as_ref().filter(|open| open.seq == seq) {
                    let placed = popup::place(menus.hwnd, open.rect).is_ok();
                    debug!(seq, placed, "menus: the window has its size (bench)");
                }
            });
        });
        let mut before = windows::Win32::Foundation::RECT::default();
        // SAFETY: our own window, and a rectangle of our own to fill.
        let read = unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &raw mut before)
        };
        if read.is_err() {
            return rect;
        }
        Rect {
            right: rect.left + before.right - before.left,
            bottom: rect.top + before.bottom - before.top,
            ..rect
        }
    }

    fn refresh_more(&mut self, owner: &Owner, rows: impl FnOnce() -> (Vec<MenuItem>, Shown)) {
        let Some(open) = self.open.as_mut().filter(|open| open.owner == *owner) else {
            return;
        };
        let (items, shown) = rows();
        if items.is_empty() {
            debug!(?owner, "menus: all of it has room again");
            self.put_away();
            return;
        }
        let sections = more_sections(items);
        let Some(mut view) = current().filter(|view| {
            view.sections != sections || view.apps != shown.apps || view.widgets != shown.widgets
        }) else {
            return;
        };
        if let Some(dock) = crate::dock::geometry() {
            let rect = card(&dock, &open.owner, &sections, open.center);
            if rect != open.rect {
                open.rect = rect;
                if let Err(err) = popup::place(self.hwnd, rect) {
                    warn!(%err, "menus: could not resize the menu");
                }
                if open.revealed {
                    let (width, height) = (rect.width(), rect.height());
                    popup::round(self.hwnd, width, height, open.radius);
                    let dark = open.look.dark;
                    self.shadow
                        .show(self.hwnd, rect, RADIUS_DIP, open.scale, dark);
                }
            }
        }
        debug!(
            ?owner,
            rows = sections.iter().map(|part| part.items.len()).sum::<usize>(),
            "menus: changed"
        );
        (view.width, view.height) = size_px(open.rect);
        view.sections = sections;
        view.apps = shown.apps;
        view.widgets = shown.widgets;
        set_shown(Some(view));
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
        // From being asked for to being on screen: what is behind it was
        // read, and its page has drawn it in its own window.
        let ms = popups::ms(open.opened.elapsed());
        debug!(seq, ms, "menus: revealed");
        let Some(app) = APP.get() else {
            return;
        };
        // Never on this thread's time: the page may still be drawing.
        let wanted = move || {
            SHOWN
                .lock()
                .is_ok_and(|shown| shown.as_ref().is_some_and(|menu| menu.seq == seq))
        };
        popups::take_keyboard(app, self.hwnd, wanted, move |took| {
            if !took.agreed {
                warn!("menus: Windows kept the keyboard elsewhere");
            }
            debug!(
                seq,
                agreed = took.agreed,
                tries = took.tries,
                waited = popups::ms(took.waited),
                held = popups::ms(took.held),
                ms = popups::ms(took.total),
                "menus: keyboard"
            );
        });
    }

    /// Takes the menu off the screen without giving the keyboard back.
    fn hide(&mut self) -> Option<Open> {
        let open = self.open.take()?;
        self.shadow.hide();
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        popups::release(Role::Menu);
        set_shown(None);
        Some(open)
    }

    fn close(&mut self, choice: Option<u32>) {
        if let Some((_, chosen)) = self.leave(choice) {
            chosen(choice);
        }
    }

    /// Closes the menu, but a choice already made in it still counts.
    fn put_away(&mut self) {
        if let Some((seq, chosen)) = self.leave(None) {
            self.away.keep(seq, chosen);
        }
    }

    /// Takes the menu off the screen and gives the keyboard back. Returns
    /// its number and what its choice does.
    fn leave(&mut self, choice: Option<u32>) -> Option<(u32, Chosen)> {
        let open = self.hide()?;
        info!(choice, keyboard = open.keyboard, "menus: closed");
        if open.keyboard {
            match open.owner {
                Owner::Widget(id) if open.on_desk => crate::widgets::refocus(id),
                _ => crate::shortcut::refocus_dock(),
            }
        } else if !opens_a_window(&open.owner, choice) {
            crate::apps::return_keyboard();
        }
        Some((open.seq, open.chosen?))
    }
}

/// Whether the choice opens a window of ours that comes forward with the
/// keyboard, or brings it forward if it is open already. The keyboard isn't
/// given back then: that is asked for on another thread, and where it came
/// second the app that had the keyboard ended up over the Settings window
/// just asked for. Whoever can't make the window gives it back.
fn opens_a_window(owner: &Owner, choice: Option<u32>) -> bool {
    *owner == Owner::Dock && matches!(choice, Some(EDIT | LICENSE | LIBRARY | SCENES | SETTINGS))
}

/// The dock's own menu (right-click on the empty glass or on Start), with
/// "Hide the dock automatically" and "Use Kaleo Dock's Alt+Tab", each ticked
/// while it is on. "Widgets" opens the library, where every widget is added,
/// and "Scenes" the page they are set on.
pub fn open_dock_menu(app: &AppHandle, keyboard: bool) {
    // Ticked for either hiding choice; a click turns hiding off, or back
    // on to the user's last choice (KD-068).
    let hides = crate::dock::hide_mode() != DockHide::Never;
    let toggled = crate::dock::toggled_hide();
    let alt_tab = crate::shortcut::alt_tab_on();
    let sections = vec![MenuSection {
        heading: None,
        scrolls: false,
        items: dock_rows(
            crate::update::ready(),
            hides,
            alt_tab,
            crate::license::menu_label(),
        ),
    }];
    let handle = app.clone();
    open(
        Owner::Dock,
        sections,
        Anchor::Pointer,
        keyboard,
        Box::new(move |chosen| match chosen {
            Some(EDIT) => crate::panel::open_edit(keyboard),
            Some(COPY_DIAGNOSTICS) => crate::diagnostics::copy_to_clipboard(&handle),
            Some(SHOW_DESKTOP) => crate::apps::show_desktop(),
            Some(LICENSE) => crate::license::open(&handle),
            Some(UPDATE) => crate::update::restart(),
            Some(LIBRARY) => crate::settings_window::open_library(&handle),
            Some(SCENES) => crate::settings_window::open_scenes(&handle),
            Some(SETTINGS) => crate::settings_window::open(&handle),
            Some(HIDE_DOCK) => crate::dock::save_hide(&handle, toggled),
            Some(ALT_TAB) => crate::shortcut::save_alt_tab(!alt_tab),
            Some(QUIT) => {
                info!("quit from the menu");
                crate::quit(&handle);
            }
            _ => {}
        }),
    );
}

/// The dock's menu, from the top. `update` is the version a restart brings.
fn dock_rows(update: Option<String>, hides: bool, alt_tab: bool, license: &str) -> Vec<MenuItem> {
    let row = |id, label: &str, icon, hint: Option<&str>| MenuItem {
        id,
        label: label.into(),
        icon,
        hint: hint.map(Into::into),
    };
    let restart = update.map(|version| plain(UPDATE, &format!("Restart to update to {version}")));
    let rows = [
        plain(EDIT, "Edit dock"),
        row(SHOW_DESKTOP, "Show desktop", MenuIcon::None, Some("Win+D")),
        checked(HIDE_DOCK, "Hide the dock automatically", hides),
        checked(ALT_TAB, "Use Kaleo Dock's Alt+Tab", alt_tab),
        plain(LIBRARY, "Widgets"),
        plain(SCENES, "Scenes"),
        plain(SETTINGS, "Settings"),
        plain(LICENSE, license),
        row(
            COPY_DIAGNOSTICS,
            "Copy diagnostics",
            MenuIcon::Document,
            None,
        ),
        row(QUIT, "Quit Kaleo Dock", MenuIcon::Dismiss, None),
    ];
    restart.into_iter().chain(rows).collect()
}

/// An entry with its name and nothing else.
fn plain(id: u32, label: &str) -> MenuItem {
    checked(id, label, false)
}

/// An entry ticked while `on`.
fn checked(id: u32, label: &str, on: bool) -> MenuItem {
    MenuItem {
        id,
        label: label.into(),
        icon: if on { MenuIcon::Check } else { MenuIcon::None },
        hint: None,
    }
}

/// The clock's menu (right-click on the clock tile, or the menu key on
/// it): "Show seconds" (or "Hide seconds") and Windows' date and time
/// settings. Until the Settings window comes, this and settings.json are
/// where the seconds option lives.
pub fn open_clock_menu(app: &AppHandle, anchor: PxRect, keyboard: bool) {
    let seconds = crate::tray::current().is_some_and(|tray| tray.clock.seconds);
    let sections = vec![MenuSection {
        heading: None,
        scrolls: false,
        items: vec![
            MenuItem {
                id: CLOCK_SECONDS,
                label: if seconds {
                    "Hide seconds"
                } else {
                    "Show seconds"
                }
                .into(),
                icon: MenuIcon::None,
                hint: None,
            },
            MenuItem {
                id: DATE_AND_TIME,
                label: "Date and time settings".into(),
                icon: MenuIcon::None,
                hint: None,
            },
        ],
    }];
    let _ = app;
    open(
        Owner::Clock,
        sections,
        Anchor::Slot(anchor),
        keyboard,
        Box::new(move |chosen| match chosen {
            Some(CLOCK_SECONDS) => crate::tray::save_seconds(!seconds),
            Some(DATE_AND_TIME) => crate::tray::open_date_and_time(),
            _ => {}
        }),
    );
}

/// What was picked in a widget's menu.
pub enum WidgetChoice {
    Size(WidgetSize),
    Pin,
    Unpin,
    Remove,
}

/// What was picked in the menu of a widget's tile in the dock.
#[derive(Clone, Copy)]
pub enum DockWidgetChoice {
    Desktop,
    Unpin,
}

/// The dock row a widget's menu offers.
#[derive(Clone, Copy)]
pub enum DockRow {
    /// The kind has no dock tile yet.
    None,
    Pin,
    Unpin,
}

/// A widget's menu (right-click on it, or the menu key): the two sizes it
/// isn't, then "Remove widget". `on`: where it is on the desktop.
pub fn open_widget_menu(
    id: u32,
    on: Anchor,
    size: WidgetSize,
    dock: DockRow,
    keyboard: bool,
    chosen: impl FnOnce(WidgetChoice) + Send + 'static,
) {
    let sizes = [
        (WidgetSize::S, WIDGET_S, "Small"),
        (WidgetSize::M, WIDGET_M, "Medium"),
        (WidgetSize::L, WIDGET_L, "Large"),
    ];
    let mut items: Vec<MenuItem> = sizes
        .iter()
        .filter(|(each, _, _)| *each != size)
        .map(|(_, id, label)| MenuItem {
            id: *id,
            label: (*label).into(),
            icon: MenuIcon::None,
            hint: None,
        })
        .collect();
    match dock {
        DockRow::None => {}
        DockRow::Pin => items.push(MenuItem {
            id: PIN_WIDGET,
            label: "Pin to dock".into(),
            icon: MenuIcon::Pin,
            hint: None,
        }),
        DockRow::Unpin => items.push(MenuItem {
            id: UNPIN_WIDGET,
            label: "Unpin from dock".into(),
            icon: MenuIcon::PinOff,
            hint: None,
        }),
    }
    items.push(MenuItem {
        id: REMOVE_WIDGET,
        label: "Remove widget".into(),
        icon: MenuIcon::Dismiss,
        hint: None,
    });
    open(
        Owner::Widget(id),
        vec![MenuSection {
            heading: None,
            scrolls: false,
            items,
        }],
        on,
        keyboard,
        Box::new(move |choice| {
            let picked = match choice {
                Some(WIDGET_S) => WidgetChoice::Size(WidgetSize::S),
                Some(WIDGET_M) => WidgetChoice::Size(WidgetSize::M),
                Some(WIDGET_L) => WidgetChoice::Size(WidgetSize::L),
                Some(PIN_WIDGET) => WidgetChoice::Pin,
                Some(UNPIN_WIDGET) => WidgetChoice::Unpin,
                Some(REMOVE_WIDGET) => WidgetChoice::Remove,
                _ => return,
            };
            chosen(picked);
        }),
    );
}

/// The rows of a widget's tile in the dock. `only`: it isn't on the desktop,
/// where a widget is set up (its city, its list).
fn dock_widget_rows(only: bool) -> Vec<MenuItem> {
    let show = only.then(|| MenuItem {
        id: WIDGET_TO_DESKTOP,
        label: "Add to desktop".into(),
        icon: MenuIcon::Desktop,
        hint: None,
    });
    let unpin = MenuItem {
        id: UNPIN_WIDGET,
        label: "Unpin from dock".into(),
        icon: MenuIcon::PinOff,
        hint: None,
    };
    show.into_iter().chain([unpin]).collect()
}

/// A widget's tile in the dock: its menu, beside the tile.
pub fn open_dock_widget_menu(
    id: u32,
    anchor: PxRect,
    keyboard: bool,
    only: bool,
    chosen: impl FnOnce(DockWidgetChoice) + Send + 'static,
) {
    open(
        Owner::Widget(id),
        vec![MenuSection {
            heading: None,
            scrolls: false,
            items: dock_widget_rows(only),
        }],
        Anchor::Slot(anchor),
        keyboard,
        Box::new(move |picked| match picked {
            Some(UNPIN_WIDGET) => chosen(DockWidgetChoice::Unpin),
            Some(WIDGET_TO_DESKTOP) => chosen(DockWidgetChoice::Desktop),
            _ => {}
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_whose_widget_isnt_on_the_desktop_can_bring_it_there() {
        let names = |only| {
            let rows = dock_widget_rows(only);
            rows.into_iter().map(|row| row.label).collect::<Vec<_>>()
        };
        assert_eq!(names(false), ["Unpin from dock"]);
        assert_eq!(names(true), ["Add to desktop", "Unpin from dock"]);
    }

    #[test]
    fn the_docks_menu_has_scenes_beside_widgets() {
        let names = |update: Option<&str>| {
            let rows = dock_rows(update.map(Into::into), true, false, "License");
            rows.into_iter().map(|row| row.label).collect::<Vec<_>>()
        };
        let rows = [
            "Edit dock",
            "Show desktop",
            "Hide the dock automatically",
            "Use Kaleo Dock's Alt+Tab",
            "Widgets",
            "Scenes",
            "Settings",
            "License",
            "Copy diagnostics",
            "Quit Kaleo Dock",
        ];
        assert_eq!(names(None), rows);
        let with_update = names(Some("1.2.0"));
        assert_eq!(with_update[0], "Restart to update to 1.2.0");
        assert_eq!(with_update[1..], rows);
        // No two rows are the same choice.
        let mut ids: Vec<u32> = dock_rows(Some("1".into()), true, true, "License")
            .iter()
            .map(|row| row.id)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), rows.len() + 1);
    }

    /// The keyboard goes to the window, never first back to the app: that
    /// put the app over Settings when it came second.
    #[test]
    fn a_choice_that_opens_a_window_of_ours_gives_no_keyboard_back() {
        for label in ["Widgets", "Scenes", "Settings", "License"] {
            let row = dock_rows(None, false, true, "License")
                .into_iter()
                .find(|row| row.label == label)
                .map(|row| row.id);
            assert!(row.is_some(), "{label}");
            assert!(opens_a_window(&Owner::Dock, row), "{label}");
            // The same number in another menu is another choice.
            assert!(!opens_a_window(&Owner::MoreWidgets, row), "{label}");
        }
        for choice in [None, Some(HIDE_DOCK), Some(ALT_TAB), Some(COPY_DIAGNOSTICS)] {
            assert!(!opens_a_window(&Owner::Dock, choice), "{choice:?}");
        }
    }

    #[test]
    fn a_row_of_more_widgets_is_its_widget_or_its_menu() {
        let (items, shown) = widget_rows(vec![HiddenWidget {
            id: 7,
            name: "Weather".into(),
            icon: "data:".into(),
            value: "18\u{b0}".into(),
        }]);
        assert_eq!((items[0].id, items[0].label.as_str()), (7, "Weather"));
        assert!(shown.apps.is_empty());
        let row = &shown.widgets[0];
        assert_eq!((row.id, row.value.as_str()), (7, "18\u{b0}"));
        let choice = |id, menu| HiddenWidgetChoice { id, menu };
        assert_eq!(widget_choice(row.id), choice(7, false));
        assert_eq!(widget_choice(row.menu), choice(7, true));
    }
}
