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
//! The windows' pictures are DWM's own, live, as in the dock's previews
//! (`kaleo_core::win::thumbnail`): the UI says where it left a box for each,
//! and they go on as the window is revealed. A minimised window has no
//! picture; its box holds the app's icon, large.
//!
//! What is behind the card is read before it shows, as for every popup
//! (`tone::look_behind`), and the look is kept while it is open.
//!
//! Everything here runs on the main thread, where the window lives. Window
//! titles are shown, never logged.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use kaleo_core::alt_tab::{
    QUICK_SWITCH, SwitchKey, SwitchList, SwitchWindow, is_quick, most_room, rows_that_fit,
};
use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::preview::fit;
use kaleo_core::win::apps::hwnd_of;
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use kaleo_core::win::thumbnail::Thumbnail;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{
    APPS, GlassLook, ICONS, SwitcherBox, SwitcherChanged, SwitcherItem, SwitcherView,
};
use crate::popups::{self, Role};

const RADIUS_DIP: f64 = 24.0;
/// Timer id on the window ("KDSW").
const REVEAL_TIMER: usize = 0x4B44_5357;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// A copy of what the UI shows, for `current` to read from any thread.
static SHOWN: Mutex<Option<SwitcherView>> = Mutex::new(None);

/// A window's live picture, and the window's size in pixels.
struct Picture {
    thumb: Thumbnail,
    size: (i32, i32),
}

/// What the UI said of layout `seq`: the card's size and the boxes for the
/// pictures, in DIP.
struct Laid {
    seq: u32,
    size: (f64, f64),
    boxes: Vec<SwitcherBox>,
}

struct Open {
    list: SwitchList,
    /// By window; none for one that is minimised or that Windows has no
    /// picture of.
    pictures: HashMap<String, Picture>,
    /// Read from what was behind the card before it showed.
    look: GlassLook,
    /// The room on the screen from top to bottom, in DIP.
    height: f64,
    /// Each window's app icon, by window.
    icons: HashMap<String, Option<String>>,
    total: usize,
    at: Instant,
    /// On screen at its laid-out size.
    revealed: bool,
    /// Laid out before [`QUICK_SWITCH`] had passed: shown when it has.
    pending: Option<Laid>,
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
pub fn drawn(seq: u32, width: f64, height: f64, boxes: Vec<SwitcherBox>) {
    with_switcher(|switcher| {
        switcher.reveal(Laid {
            seq,
            size: (width, height),
            boxes,
        });
    });
}

/// The surfaces turned solid with the switcher open: it takes `look`, as
/// one opened now would. Main thread.
pub fn retone(look: GlassLook) {
    with_switcher(|switcher| {
        if let Some(open) = switcher.open.as_mut()
            && open.look != look
        {
            open.look = look;
            switcher.publish();
        }
    });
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
                        picture: !window.minimized,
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
        let pictured: Vec<String> = items
            .iter()
            .filter(|item| item.picture)
            .map(|item| item.id.clone())
            .collect();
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
        let area = work_area(dock.monitor);
        let height = f64::from(area.height()) / dock.scale;
        let room = centred(area, most_room(total, height), dock.scale);
        let look = crate::tone::look_behind(room, dock.scale, "switcher");
        self.open = Some(Open {
            list,
            pictures: self.pictures_of(pictured),
            look,
            height,
            icons,
            total,
            at: Instant::now(),
            revealed: false,
            pending: None,
            moved: 0,
        });
        popup::veil(self.hwnd);
        if let Err(err) = popup::place(self.hwnd, room) {
            warn!(%err, "switcher: could not place the window");
        }
        popup::show(self.hwnd);
        popups::blur(true);
        self.publish();
    }

    /// The live pictures of the windows `ids`, not drawn yet.
    fn pictures_of(&self, ids: Vec<String>) -> HashMap<String, Picture> {
        ids.into_iter()
            .filter_map(|id| {
                let source = hwnd_of(id.parse::<u64>().ok()?);
                let thumb = Thumbnail::register(self.hwnd, source)
                    .inspect_err(|err| debug!(%err, "switcher: no picture of a window"))
                    .ok()?;
                let size = thumb.source_size()?;
                Some((id, Picture { thumb, size }))
            })
            .collect()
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
                picture: open.pictures.contains_key(&window.id),
            })
            .collect();
        set_shown(Some(SwitcherView {
            rows: rows_that_fit(open.height, !open.list.filter().is_empty()),
            seq: self.seq,
            windows,
            selected: u32::try_from(open.list.selected_at()).unwrap_or(0),
            filter: open.list.filter().to_owned(),
            total: u32::try_from(open.total).unwrap_or(u32::MAX),
            look: open.look,
        }));
    }

    fn reveal(&mut self, laid: Laid) {
        let (seq, size_dip) = (laid.seq, laid.size);
        if seq != self.seq || !(size_dip.0.is_finite() && size_dip.1.is_finite()) {
            return;
        }
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let early = QUICK_SWITCH.saturating_sub(open.at.elapsed());
        if !open.revealed && !early.is_zero() {
            // A quick Alt+Tab shows nothing: wait until it can't be one.
            open.pending = Some(laid);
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
        self.shadow
            .show(self.hwnd, rect, RADIUS_DIP, dock.scale, open.look.dark);
        let lost = open.draw_pictures(&laid.boxes, dock.scale);
        if !open.revealed {
            open.revealed = true;
            kaleo_core::win::shortcut_keys::switcher_shown();
            info!(
                seq,
                pictures = open.pictures.len(),
                "shortcuts: Alt+Tab shown"
            );
        }
        if lost {
            // Their boxes take the icon.
            self.publish();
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
        let Some(open) = self.open.take() else {
            return;
        };
        popup::stop_soon(self.hwnd, REVEAL_TIMER);
        self.shadow.hide();
        popup::veil(self.hwnd);
        popup::hide(self.hwnd);
        // Its pictures go with it, not a frame before it.
        drop(open);
        popups::release(Role::Switcher);
        set_shown(None);
    }
}

impl Open {
    /// Draws each window's picture in the box the UI left for it, and takes
    /// those the filter left out off. `true`: a window went meanwhile, and
    /// its picture with it.
    fn draw_pictures(&mut self, boxes: &[SwitcherBox], scale: f64) -> bool {
        let before = self.pictures.len();
        self.pictures.retain(|id, Picture { thumb, size }| {
            let space = boxes.iter().find(|space| space.id == *id);
            let shown = space.map(|space| fit(*size, px(space, scale)));
            thumb
                .show(shown.unwrap_or_default(), shown.is_some())
                .inspect_err(|err| debug!(%err, "switcher: a window's picture went"))
                .is_ok()
        });
        self.pictures.len() < before
    }
}

/// The box `space` in the window's own pixels.
fn px(space: &SwitcherBox, scale: f64) -> Rect {
    let (left, top) = (to_px(space.x, scale), to_px(space.y, scale));
    Rect {
        left,
        top,
        right: left + to_px(space.width, scale),
        bottom: top + to_px(space.height, scale),
    }
}

/// [`QUICK_SWITCH`] has passed since the switcher opened: what was laid
/// out by then shows.
unsafe extern "system" fn reveal_due(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    with_switcher(|switcher| {
        if let Some(laid) = switcher.open.as_mut().and_then(|open| open.pending.take()) {
            switcher.reveal(laid);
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
