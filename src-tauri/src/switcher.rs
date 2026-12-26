//! Kaleo's Alt+Tab switcher (opt-in, `kaleo_core::alt_tab`), in the
//! popups' shared web view (`popups`): the open windows the dock knows, the
//! one used last first (`alt_tab::Place`), as cards centred on the work area
//! of the dock's screen. The keyboard stays with the window in front; the
//! keyboard hook hands each key here.
//!
//! Shown in two steps, like the other popups: the window is put on screen
//! clipped to one clear pixel, the UI lays the cards out and answers
//! `switcher_drawn` with its size, and only then is the window sized,
//! placed and revealed. Only then does the hook keep the keys
//! (`shortcut_keys::switcher_shown`); until it does they go to Windows. So
//! nothing before that may take longer the more windows are open.
//!
//! The windows' pictures are DWM's own, live, as in the dock's previews
//! (`kaleo_core::win::thumbnail`): the UI says where it left a box for each,
//! and only those are asked for, right after the window is revealed. A
//! minimised window has no picture; its box holds the app's icon, large.
//!
//! What is behind the card is read before it shows, as for every popup
//! (`tone::look_behind`), and the look is kept while it is open.
//!
//! Everything here runs on the main thread, where the window lives. Window
//! titles are shown, never logged.

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::alt_tab::{
    Place, QUICK_SWITCH, SwitchKey, SwitchList, SwitchWindow, is_quick, most_room, rows_that_fit,
};
use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::preview::fit;
use kaleo_core::win::apps::{hwnd_of, is_always_on_top, last_used, top_level_windows};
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
    /// The windows with a box for their picture: not one that is minimised
    /// or that Windows turned out to have no picture of.
    pictured: HashSet<String>,
    /// The pictures of those that had a box so far, by window.
    pictures: HashMap<String, Picture>,
    /// Read from what was behind the card before it showed.
    look: GlassLook,
    /// The room on the screen from top to bottom, in DIP.
    height: f64,
    /// Each window's app icon, by window.
    icons: HashMap<String, Option<String>>,
    total: usize,
    at: Instant,
    /// How long the UI took to lay the first cards out.
    laid_out: Option<Duration>,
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

/// The windows the dock knows in the switcher's order ([`Place`]), with
/// their apps and icons.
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
    let used: HashMap<String, usize> = last_used()
        .into_iter()
        .enumerate()
        .map(|(since, window)| (window.to_string(), since))
        .collect();
    let mut placed: Vec<(Place, SwitcherItem)> = top_level_windows()
        .into_iter()
        .filter_map(|hwnd| {
            let item = known.remove(&hwnd.to_string())?;
            let since = used.get(&item.id).copied();
            let place = Place::of(!item.picture, since, is_always_on_top(hwnd));
            Some((place, item))
        })
        .collect();
    // Stable: the same place keeps Windows' order, the higher one first.
    placed.sort_by_key(|(place, _)| *place);
    placed.into_iter().map(|(_, item)| item).collect()
}

impl Switcher {
    fn open(&mut self, back: bool) {
        let at = Instant::now();
        let items = windows_now();
        let total = items.len();
        let pictured: HashSet<String> = items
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
            pictured,
            pictures: HashMap::new(),
            look,
            height,
            icons,
            total,
            at,
            laid_out: None,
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
        debug!(told_ms = ms(at.elapsed()), "switcher: the UI was told");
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
                picture: open.pictured.contains(&window.id),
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
        if open.laid_out.is_none() {
            open.laid_out = Some(open.at.elapsed());
        }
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
        let due_ms = ms(open.at.elapsed());
        let rect = centred(work_area(dock.monitor), size_dip, dock.scale);
        if let Err(err) = popup::place(self.hwnd, rect) {
            warn!(%err, "switcher: could not place the window");
            return;
        }
        let placed_ms = ms(open.at.elapsed());
        popup::round(
            self.hwnd,
            rect.width(),
            rect.height(),
            to_px(RADIUS_DIP, dock.scale),
        );
        let first = !open.revealed;
        if first {
            // The card is on screen: said before its shadow and the pictures,
            // which take longer the bigger it is.
            open.revealed = true;
            kaleo_core::win::shortcut_keys::switcher_shown();
        }
        let shown_ms = ms(open.at.elapsed());
        self.shadow
            .show(self.hwnd, rect, RADIUS_DIP, dock.scale, open.look.dark);
        let shadow_ms = ms(open.at.elapsed());
        let lost = open.draw_pictures(self.hwnd, &laid.boxes, dock.scale);
        // Where the pictures' boxes are on the screen, for the look at the
        // glass beside them.
        let pictures = || {
            let boxes = laid.boxes.iter().map(|space| px(space, dock.scale));
            boxes.map(|space| moved(space, rect)).collect()
        };
        crate::popup_blur::shows(self.hwnd, pictures, first);
        if first {
            info!(
                seq,
                cards = laid.boxes.len(),
                laid_out_ms = ms(open.laid_out.unwrap_or_default()),
                due_ms,
                placed_ms,
                shown_ms,
                shadow_ms,
                pictures = open.pictures.len(),
                pictures_ms = ms(open.at.elapsed()),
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
    /// Draws each window's picture in the box the UI left for it, asking
    /// Windows for those not asked for yet, and takes the others off.
    /// `true`: Windows has no picture for a box, or none any more.
    fn draw_pictures(&mut self, hwnd: HWND, boxes: &[SwitcherBox], scale: f64) -> bool {
        let before = self.pictured.len();
        for (id, picture) in &self.pictures {
            if !boxes.iter().any(|space| space.id == *id) {
                // Fails only for a window that went: nothing shows either.
                let _ = picture.thumb.show(Rect::default(), false);
            }
        }
        for space in boxes {
            let drawn = match self.pictures.entry(space.id.clone()) {
                Entry::Occupied(known) => known.get().draw(space, scale),
                Entry::Vacant(new) => Picture::of(hwnd, &space.id)
                    .is_some_and(|picture| new.insert(picture).draw(space, scale)),
            };
            if !drawn {
                self.pictures.remove(&space.id);
                self.pictured.remove(&space.id);
            }
        }
        self.pictured.len() < before
    }
}

impl Picture {
    /// The live picture of the window `id` in `hwnd`, not drawn yet.
    fn of(hwnd: HWND, id: &str) -> Option<Self> {
        let source = hwnd_of(id.parse::<u64>().ok()?);
        let thumb = Thumbnail::register(hwnd, source)
            .inspect_err(|err| debug!(%err, "switcher: no picture of a window"))
            .ok()?;
        let size = thumb.source_size()?;
        Some(Self { thumb, size })
    }

    /// Draws it in the box `space`; `false` if its window went meanwhile.
    fn draw(&self, space: &SwitcherBox, scale: f64) -> bool {
        self.thumb
            .show(fit(self.size, px(space, scale)), true)
            .inspect_err(|err| debug!(%err, "switcher: a window's picture went"))
            .is_ok()
    }
}

fn ms(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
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

/// `space`, in the pixels of the window at `window`, on the screen.
fn moved(space: Rect, window: Rect) -> Rect {
    Rect {
        left: window.left + space.left,
        top: window.top + space.top,
        right: window.left + space.right,
        bottom: window.top + space.bottom,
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
