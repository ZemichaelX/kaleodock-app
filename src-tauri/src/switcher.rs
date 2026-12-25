//! Kaleo's Alt+Tab switcher (opt-in, `kaleo_core::alt_tab`), in the
//! popups' shared web view (`popups`): the open windows the dock knows, in
//! z-order, as cards centred on the work area of the dock's screen. The keyboard stays with
//! the window in front; the keyboard hook hands each key here.
//!
//! Shown in two steps, like the other popups: the window is put on screen
//! clipped to one clear pixel, the UI lays the cards out and answers
//! `switcher_drawn` with its size, and only then is the window sized,
//! placed and revealed. Only then does the hook keep the keys
//! (`shortcut_keys::switcher_shown`); until it does they go to Windows.
//!
//! Everything here runs on the main thread, where the window lives. Window
//! titles are shown, never logged.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use kaleo_core::alt_tab::{QUICK_SWITCH, SwitchKey, SwitchList, SwitchWindow, is_quick};
use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{APPS, ICONS, SwitcherChanged, SwitcherItem, SwitcherView};
use crate::popups::{self, Role};

/// The card's width (Figma 689:64838) and the most it may be tall, in DIP.
const ROOM_DIP: (f64, f64) = (944.0, 640.0);
const RADIUS_DIP: f64 = 24.0;
/// Timer id on the window ("KDSW").
const REVEAL_TIMER: usize = 0x4B44_5357;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of what the UI shows, for `current` to read from any thread.
static SHOWN: Mutex<Option<SwitcherView>> = Mutex::new(None);

struct Open {
    list: SwitchList,
    /// Each window's app icon, by window.
    icons: HashMap<String, Option<String>>,
    total: usize,
    at: Instant,
    /// On screen at its laid-out size.
    revealed: bool,
    /// Laid out before [`QUICK_SWITCH`] had passed: shown when it has.
    pending: Option<(u32, (f64, f64))>,
    moved: u32,
}

struct Switcher {
    hwnd: HWND,
    seq: u32,
    open: Option<Open>,
    shadow: SurfaceShadow,
}

thread_local! {
    static SWITCHER: RefCell<Option<Switcher>> = const { RefCell::new(None) };
}

fn with_switcher(f: impl FnOnce(&mut Switcher)) {
    SWITCHER.with(|cell| {
        if let Ok(mut switcher) = cell.try_borrow_mut()
            && let Some(switcher) = switcher.as_mut()
        {
            f(switcher);
        }
    });
}

/// From now on the switcher can tell its UI what it shows.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Takes the shared popup window for the switcher (hidden). Main thread.
pub fn init(hwnd: HWND) {
    SWITCHER.with(|cell| {
        if let Ok(mut switcher) = cell.try_borrow_mut() {
            *switcher = Some(Switcher {
                hwnd,
                seq: 0,
                open: None,
                shadow: SurfaceShadow::default(),
            });
        }
    });
}

/// What the switcher's UI shows now.
pub fn current() -> Option<SwitcherView> {
    SHOWN.lock().ok().and_then(|shown| shown.clone())
}

/// A key the hook took for the switcher. Main thread.
pub fn key(key: SwitchKey) {
    with_switcher(|switcher| match key {
        SwitchKey::Open { back } => switcher.open(back),
        SwitchKey::Cancel => {
            if switcher.open.is_some() {
                info!("shortcuts: Alt+Tab cancelled");
            }
            switcher.hide();
        }
        SwitchKey::Choose => switcher.choose(),
        SwitchKey::Move(_) | SwitchKey::Type(_) | SwitchKey::Erase => {
            if let Some(open) = switcher.open.as_mut() {
                open.list.apply(key);
                if matches!(key, SwitchKey::Move(_)) {
                    open.moved += 1;
                }
            }
            switcher.publish();
        }
    });
}

/// The UI laid `seq` out at `width` x `height` (DIP): sized, placed and
/// revealed, centred on the dock's screen.
pub fn drawn(seq: u32, width: f64, height: f64) {
    with_switcher(|switcher| switcher.reveal(seq, (width, height)));
}

/// Closes the switcher at once, choosing nothing.
pub fn close_now() {
    with_switcher(Switcher::hide);
}

/// The windows the dock knows, front first, with their apps and icons.
fn windows_now() -> Vec<SwitcherItem> {
    let icons: HashMap<String, String> = ICONS
        .lock()
        .map(|icons| {
            icons
                .iter()
                .map(|icon| (icon.key.clone(), icon.url.clone()))
                .collect()
        })
        .unwrap_or_default();
    let mut known: HashMap<String, SwitcherItem> = HashMap::new();
    if let Ok(apps) = APPS.lock() {
        for app in apps.iter() {
            for window in &app.windows {
                known.insert(
                    window.id.clone(),
                    SwitcherItem {
                        id: window.id.clone(),
                        title: window.title.clone(),
                        app: app.name.clone(),
                        icon: icons.get(&app.key).cloned(),
                    },
                );
            }
        }
    }
    kaleo_core::win::apps::top_level_windows()
        .into_iter()
        .filter_map(|hwnd| known.remove(&hwnd.to_string()))
        .collect()
}

impl Switcher {
    fn open(&mut self, back: bool) {
        let items = windows_now();
        let total = items.len();
        let icons = items
            .iter()
            .map(|item| (item.id.clone(), item.icon.clone()))
            .collect();
        let list = SwitchList::new(
            items
                .into_iter()
                .map(|item| SwitchWindow {
                    id: item.id,
                    title: item.title,
                    app: item.app,
                })
                .collect(),
            None,
            back,
        );
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let Some(covered) = popups::claim(Role::Switcher) else {
            return;
        };
        if covered {
            popup::settle();
        }
        info!(windows = total, back, "shortcuts: Alt+Tab");
        self.open = Some(Open {
            list,
            icons,
            total,
            at: Instant::now(),
            revealed: false,
            pending: None,
            moved: 0,
        });
        popup::veil(self.hwnd);
        let room = centred(work_area(dock.monitor), ROOM_DIP, dock.scale);
        if let Err(err) = popup::place(self.hwnd, room) {
            warn!(%err, "switcher: could not place the window");
        }
        popup::show(self.hwnd);
        popups::blur(true);
        self.publish();
    }

    /// Tells the UI what to show now.
    fn publish(&mut self) {
        let Some(open) = self.open.as_ref() else {
            return;
        };
        self.seq = self.seq.wrapping_add(1);
        let windows = open
            .list
            .shown()
            .into_iter()
            .map(|window| SwitcherItem {
                id: window.id.clone(),
                title: window.title.clone(),
                app: window.app.clone(),
                icon: open.icons.get(&window.id).cloned().flatten(),
            })
            .collect();
        set_shown(Some(SwitcherView {
            seq: self.seq,
            windows,
            selected: u32::try_from(open.list.selected_at()).unwrap_or(0),
            filter: open.list.filter().to_owned(),
            total: u32::try_from(open.total).unwrap_or(u32::MAX),
            look: crate::ipc::GlassLook {
                dark: crate::tone::current().is_dark(),
                guard: if crate::popup_blur::stays_black() {
                    100
                } else {
                    0
                },
            },
        }));
    }

    fn reveal(&mut self, seq: u32, size_dip: (f64, f64)) {
        if seq != self.seq || !(size_dip.0.is_finite() && size_dip.1.is_finite()) {
            return;
        }
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let early = QUICK_SWITCH.saturating_sub(open.at.elapsed());
        if !open.revealed && !early.is_zero() {
            // A quick Alt+Tab shows nothing: wait until it can't be one.
            open.pending = Some((seq, size_dip));
            popup::run_after(self.hwnd, REVEAL_TIMER, early, Some(reveal_due));
            return;
        }
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let rect = centred(work_area(dock.monitor), size_dip, dock.scale);
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "switcher: could not place the window");
            return;
        }
        popup::round(
            self.hwnd,
            rect.width(),
            rect.height(),
            to_px(RADIUS_DIP, dock.scale),
        );
        let dark = crate::tone::current().is_dark();
        self.shadow
            .show(self.hwnd, rect, RADIUS_DIP, dock.scale, dark);
        if !open.revealed {
            open.revealed = true;
            kaleo_core::win::shortcut_keys::switcher_shown();
            info!(seq, "shortcuts: Alt+Tab shown");
        }
    }

    /// Alt let go, or Enter: the chosen window comes forward, the way the
    /// dock brings one forward. Quick and not yet shown: the one before.
    fn choose(&mut self) {
        let Some(open) = self.open.as_ref() else {
            return;
        };
        let quick = is_quick(open.at, Instant::now(), open.revealed);
        let chosen = open.list.selected().map(|window| window.id.clone());
        info!(
            quick,
            moved = open.moved,
            typed = open.list.filter().chars().count(),
            shown = open.list.shown().len(),
            chosen = chosen.is_some(),
            "shortcuts: Alt+Tab chose"
        );
        self.hide();
        if let Some(id) = chosen {
            crate::apps::focus_window(&id);
        }
    }

    fn hide(&mut self) {
        if self.open.take().is_none() {
            return;
        }
        popup::stop_soon(self.hwnd, REVEAL_TIMER);
        self.shadow.hide();
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        popups::release(Role::Switcher);
        set_shown(None);
    }
}

/// [`QUICK_SWITCH`] has passed since the switcher opened: what was laid
/// out by then shows.
unsafe extern "system" fn reveal_due(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_switcher(|switcher| {
        if let Some((seq, size)) = switcher.open.as_mut().and_then(|open| open.pending.take()) {
            switcher.reveal(seq, size);
        }
    });
}

/// The part of `monitor` windows use: without the dock's reserved room.
fn work_area(monitor: Rect) -> Rect {
    kaleo_core::win::monitor::work_area(monitor).unwrap_or(monitor)
}

/// `size_dip` centred on `monitor`, in physical pixels.
fn centred(monitor: Rect, size_dip: (f64, f64), scale: f64) -> Rect {
    let width = to_px(size_dip.0, scale).min(monitor.width());
    let height = to_px(size_dip.1, scale).min(monitor.height());
    let left = monitor.left + (monitor.width() - width) / 2;
    let top = monitor.top + (monitor.height() - height) / 2;
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn set_shown(view: Option<SwitcherView>) {
    if let Ok(mut shown) = SHOWN.lock() {
        shown.clone_from(&view);
    }
    if let Some(app) = APP.get()
        && let Err(err) = SwitcherChanged(view).emit_to(app, popups::LABEL)
    {
        warn!(%err, "the switcher's UI was not told");
    }
}
