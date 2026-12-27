//! Kaleo's Alt+Tab switcher (opt-in, `kaleo_core::alt_tab`), in the
//! popups' shared web view (`popups`): the open windows the dock knows, the
//! one used last first (`alt_tab::Place`), as cards centred on the work area
//! of the dock's screen. The keyboard stays with the window in front; the
//! keyboard hook hands each key here.
//!
//! Shown in two steps, like the other popups: the window is put on screen
//! clipped to one clear pixel, the UI lays the cards out and answers
//! `switcher_drawn` with its size, and only then is the window sized,
//! placed and revealed. Just before that the hook is asked
//! (`shortcut_keys::switcher_shown`): it keeps the keys from there on, or
//! has given them to Windows meanwhile, and then this switcher never shows.
//! So nothing before that may take longer the more windows are open.
//!
//! The windows' pictures are DWM's own, live, as in the dock's previews
//! (`kaleo_core::win::thumbnail`): the UI says where it left a box for each,
//! and only those are asked for, right after the window is revealed. The
//! boxes have their windows' own shapes, from the windows' rectangles
//! (`kaleo_core::switcher_rows`). A minimised window has no picture; its box
//! holds the app's icon, large.
//!
//! The mouse works too, and never takes the keyboard: the page says what the
//! pointer is on, and a card that comes to lie under a resting one is not
//! chosen, by where Windows says the pointer is ([`SLOP`]).
//!
//! What is behind the card is read before it shows, as for every popup, and
//! the look is kept while it is open. The reading goes on beside the page's
//! work, which starts in the look of the last time (KD-439): one after the
//! other they take longer than the 250 ms there are on a slow day.
//!
//! Everything here runs on the main thread, where the window lives. Window
//! titles are shown, never logged.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::alt_tab::{Place, QUICK_SWITCH, SwitchKey, SwitchList, SwitchWindow, is_quick};
use kaleo_core::appbar::{Rect, to_px};
use kaleo_core::preview::fit;
use kaleo_core::switcher_rows::{Room, Rows, Size};
use kaleo_core::win::apps::{
    hwnd_of, in_front_as, is_always_on_top, last_used, lone_dialog, program_icon, top_level_windows,
};
use kaleo_core::win::popup;
use kaleo_core::win::shadow::SurfaceShadow;
use kaleo_core::win::thumbnail::{Thumbnail, window_size};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::Foundation::HWND;

use crate::ipc::{
    APPS, GlassLook, ICONS, SwitcherBox, SwitcherChanged, SwitcherItem, SwitcherRow, SwitcherView,
};
use crate::popups::{self, Role};

const RADIUS_DIP: f64 = 24.0;
/// Timer id on the window ("KDSW").
const REVEAL_TIMER: usize = 0x4B44_5357;
/// While the switcher is on screen, Alt is looked at this often: one whose
/// release the hook never heard (Kaleo hung meanwhile) must not leave the
/// switcher standing.
const LET_GO_TIMER: usize = 0x4B44_534C;
const LOOK_AT_ALT: Duration = Duration::from_millis(500);
/// How far, in DIP, the pointer goes from where it rested before it chooses:
/// a nudge of the desk moves it by less.
const SLOP: f64 = 4.0;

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

/// What the switcher keeps of a window beside its names.
struct Kept {
    /// Its app's icon.
    icon: Option<String>,
    /// Its own size in DIP; `None` when it is minimised and Windows has no
    /// picture of it.
    size: Size,
    /// Windows has a picture of it, or was not asked yet.
    pictured: bool,
}

/// The windows as it opens.
struct Now {
    windows: Vec<SwitchWindow>,
    kept: HashMap<String, Kept>,
    pictures: HashMap<String, Picture>,
}

/// When each step on the way to the screen was done, in ms after the Tab.
#[derive(Default)]
struct Took {
    /// The key was with the UI thread.
    queued: u64,
    /// The windows were listed.
    listed: u64,
    /// The popups' window was taken from what had it.
    claimed: u64,
    /// The page was told.
    told: u64,
    /// The window was on the screen, clipped, at its largest.
    window: u64,
    /// What is behind it was read: until then its look is a guess.
    toned: Option<u64>,
    /// The page had the first cards laid out.
    laid_out: Option<u64>,
    /// How much of that the page counted itself, from hearing of it.
    page: u32,
    /// It could have shown: laid out in the look that was read.
    ready: Option<u64>,
    /// Not in the look it guessed: the page drew it twice.
    relooked: bool,
}

struct Open {
    list: SwitchList,
    kept: HashMap<String, Kept>,
    /// The pictures of those that had a box so far, by window.
    pictures: HashMap<String, Picture>,
    /// Read from what was behind the card before it showed.
    look: GlassLook,
    /// The room on the screen.
    room: Room,
    /// The height of the pictures, chosen when it opened.
    picture: f64,
    /// The windows the filter lets through, laid out, the first row in view,
    /// and the card's width, which never gets less while it is open.
    rows: Rows,
    first: usize,
    width: f64,
    /// Where the pointer rested, and whether it has moved from there and so
    /// made the choice. A key takes the choice back.
    rested: (i32, i32),
    pointed: bool,
    /// When Tab went down, by the hook: what is slow counts from there, as
    /// the hook's own 250 ms do.
    at: Instant,
    /// Which Alt+Tab it is, as the hook counts them.
    opening: u32,
    /// How long each step took, for the log.
    took: Took,
    /// On screen at its laid-out size.
    revealed: bool,
    /// Alt was up at the last look ([`LOOK_AT_ALT`]). Up twice, the release
    /// isn't on its way any more.
    alt_up: bool,
    /// Laid out before [`QUICK_SWITCH`] had passed or what is behind it was
    /// read: shown when both are so.
    pending: Option<Laid>,
    /// Dialogs' icons, by window, that came after the page was told and
    /// before the card showed. They go on once it shows: laying out anew
    /// would hold it up.
    late_icons: Vec<(String, String)>,
    moved: u32,
}

struct Switcher {
    hwnd: HWND,
    seq: u32,
    open: Option<Open>,
    shadow: SurfaceShadow,
    /// What it looked like the last time: the guess for the next one.
    last_look: Option<GlassLook>,
}

thread_local! {
    static SWITCHER: RefCell<Option<Switcher>> = const { RefCell::new(None) };
    static DIALOG_ICONS: RefCell<DialogIcons> = RefCell::new(HashMap::new());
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
    if APP.set(app.clone()).is_ok() {
        // The dock's apps don't change when a dialog of its own closes.
        kaleo_core::win::apps::on_window_closed(Arc::new(|_| apps_changed()));
    }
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
                last_look: None,
            });
        }
    });
}

/// What the switcher's UI shows now.
pub fn current() -> Option<SwitcherView> {
    SHOWN.lock().ok().and_then(|shown| shown.clone())
}

/// A key the hook took `at` for the switcher of `opening`. Main thread.
pub fn key(key: SwitchKey, opening: u32, at: Instant) {
    with_switcher(|switcher| match key {
        SwitchKey::Open { back } => switcher.open(back, opening, at),
        SwitchKey::Cancel => {
            if switcher.open.is_some() {
                info!("shortcuts: Alt+Tab cancelled");
            }
            switcher.hide();
        }
        SwitchKey::Choose => switcher.choose(),
        SwitchKey::Move(_) | SwitchKey::Type(_) | SwitchKey::Erase => {
            if let Some(open) = switcher.open.as_mut() {
                open.list.apply(key, &open.rows);
                open.rest();
                if matches!(key, SwitchKey::Move(_)) {
                    open.moved += 1;
                }
            }
            switcher.publish();
        }
    });
}

/// The UI laid `seq` out at `width` x `height` (DIP): sized, placed and
/// revealed, centred on the dock's screen. `page_ms`: since it heard of it.
pub fn drawn(seq: u32, width: f64, height: f64, boxes: Vec<SwitcherBox>, page_ms: u32) {
    #[cfg(feature = "bench")]
    crate::bench::alt_tab_late();
    with_switcher(|switcher| {
        if let Some(open) = switcher.open.as_mut()
            && open.took.laid_out.is_none()
        {
            open.took.laid_out = Some(ms(open.at.elapsed()));
            open.took.page = page_ms;
        }
        switcher.reveal(Laid {
            seq,
            size: (width, height),
            boxes,
        });
    });
}

/// The pointer is on the card of window `id`, or pressed it (`down`).
pub fn point(id: &str, down: bool) {
    with_switcher(|switcher| switcher.point(id, down));
}

/// The card of window `id` was pressed: it comes forward and the switcher
/// goes, also while Alt is held.
pub fn press(id: &str) {
    with_switcher(|switcher| switcher.press(id));
}

/// The close button of window `id` was pressed. Its card goes once the
/// window has ([`apps_changed`]): one that asks to save stays.
pub fn close_window(id: &str) {
    with_switcher(|switcher| {
        if let Some(open) = switcher.open.as_ref()
            && open.kept.contains_key(id)
        {
            info!("shortcuts: Alt+Tab asks a window to close");
            crate::apps::close_window(id);
        }
    });
}

/// The dock's windows changed or one closed: those gone leave the switcher. From
/// any thread.
pub fn apps_changed() {
    if current().is_some()
        && let Some(app) = APP.get()
    {
        let _ = app.run_on_main_thread(|| with_switcher(Switcher::drop_closed));
    }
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

/// The windows the dock knows in the switcher's order ([`Place`]), and what
/// is kept of each, its size in DIP at `scale`. The pictures of the minimised
/// ones, for `hwnd`: their rectangles don't say how large they are, nor
/// whether Windows has any.
fn windows_now(hwnd: HWND, scale: f64) -> Now {
    let icons: HashMap<String, String> = ICONS
        .lock()
        .map(|icons| {
            icons
                .iter()
                .map(|icon| (icon.key.clone(), icon.url.clone()))
                .collect()
        })
        .unwrap_or_default();
    // Each with its app's icon, and whether it is minimised.
    let mut known: HashMap<String, (SwitchWindow, Option<String>, bool)> = HashMap::new();
    if let Ok(apps) = APPS.lock() {
        for app in apps.iter() {
            for window in &app.windows {
                let one = SwitchWindow {
                    id: window.id.clone(),
                    title: window.title.clone(),
                    app: app.name.clone(),
                };
                let icon = icons.get(&app.key).cloned();
                known.insert(window.id.clone(), (one, icon, window.minimized));
            }
        }
    }
    let used: HashMap<String, usize> = last_used()
        .into_iter()
        .enumerate()
        .map(|(since, window)| (window.to_string(), since))
        .collect();
    let mut kept = HashMap::new();
    let mut pictures = HashMap::new();
    let mut placed: Vec<(Place, SwitchWindow)> = top_level_windows()
        .into_iter()
        .enumerate()
        .filter_map(|(over, source)| {
            let (window, icon, minimized) = known
                .remove(&source.to_string())
                .or_else(|| alone(source))?;
            // With a dialog in front, its owner is what counts as in use.
            let since = used
                .get(&window.id)
                .or_else(|| used.get(&in_front_as(source).to_string()))
                .copied();
            let place = Place::of(minimized, since, is_always_on_top(source), over);
            let size = if minimized {
                let picture = Picture::of(hwnd, &window.id);
                let size = picture.as_ref().map(|picture| picture.size);
                pictures.extend(picture.map(|picture| (window.id.clone(), picture)));
                size
            } else {
                window_size(HWND(source as _))
            };
            let shows = !minimized || size.is_some();
            let size =
                size.map(|(width, height)| (f64::from(width) / scale, f64::from(height) / scale));
            kept.insert(
                window.id.clone(),
                Kept {
                    icon,
                    size,
                    pictured: shows,
                },
            );
            Some((place, window))
        })
        .collect();
    // Windows may use a closed one's handle again.
    DIALOG_ICONS.with_borrow_mut(|icons| icons.retain(|id, _| kept.contains_key(id)));
    // Stable: the same place keeps Windows' order, the higher one first.
    placed.sort_by_key(|(place, _)| *place);
    Now {
        windows: placed.into_iter().map(|(_, window)| window).collect(),
        kept,
        pictures,
    }
}

/// The icons of the dialogs of their own seen so far, by window: `None` while
/// it is read, or if there is none. On the main thread, like the switcher.
type DialogIcons = HashMap<String, Option<String>>;

/// The size their icons are read at: the cards show them large, too, at 200 %.
const DIALOG_ICON_PX: u32 = 96;

/// A dialog of its own (KD-458), which the dock has no window for. Its title
/// stands for its app too.
fn alone(source: isize) -> Option<(SwitchWindow, Option<String>, bool)> {
    let (title, minimized) = lone_dialog(source)?;
    let id = source.to_string();
    let icon = DIALOG_ICONS.with_borrow_mut(|icons| {
        icons
            .entry(id.clone())
            .or_insert_with(|| {
                read_icon(source);
                None
            })
            .clone()
    });
    let window = SwitchWindow {
        id,
        app: title.clone(),
        title,
    };
    Some((window, icon, minimized))
}

/// Reads the icon of the program `source` belongs to, off this thread: the
/// keys don't wait for a file. The card gets it when it is there.
fn read_icon(source: isize) {
    drop(tauri::async_runtime::spawn_blocking(move || {
        let Some(png) = program_icon(source, DIALOG_ICON_PX) else {
            return;
        };
        let url = format!("data:image/png;base64,{}", crate::apps::base64(&png));
        if let Some(app) = APP.get() {
            let _ = app.run_on_main_thread(move || {
                let id = source.to_string();
                DIALOG_ICONS.with_borrow_mut(|icons| icons.insert(id.clone(), Some(url.clone())));
                with_switcher(|switcher| switcher.icon_came(&id, url));
            });
        }
    }));
}

/// Reads the screen at `rect`, behind the switcher of `opening`, off this
/// thread, while the page lays the cards out. The switcher's own window
/// isn't in the way: it is clipped to one clear pixel until it is revealed,
/// which waits for this.
fn read_behind(opening: u32, rect: Rect, scale: f64) {
    drop(tauri::async_runtime::spawn_blocking(move || {
        let seen = crate::tone::read_behind(rect, scale, "switcher");
        if let Some(app) = APP.get() {
            let _ = app.run_on_main_thread(move || {
                with_switcher(|switcher| switcher.toned(opening, rect, seen));
            });
        }
    }));
}

impl Switcher {
    fn open(&mut self, back: bool, opening: u32, at: Instant) {
        let mut took = Took {
            queued: ms(at.elapsed()),
            ..Took::default()
        };
        let Some(dock) = crate::dock::geometry() else {
            return;
        };
        let Now {
            windows,
            kept,
            pictures,
        } = windows_now(self.hwnd, dock.scale);
        let away = pictures.len();
        let total = windows.len();
        let sizes: Vec<Size> = windows.iter().map(|window| kept[&window.id].size).collect();
        let list = SwitchList::new(windows, None, back);
        took.listed = ms(at.elapsed());
        let Some(covered) = popups::claim(Role::Switcher) else {
            return;
        };
        if covered {
            popup::settle();
        }
        took.claimed = ms(at.elapsed());
        info!(
            windows = total,
            minimised_pictures = away,
            minimised_icons = kept.values().filter(|kept| !kept.pictured).count(),
            back,
            "shortcuts: Alt+Tab"
        );
        let area = work_area(dock.monitor);
        let room = Room {
            width: f64::from(area.width()) / dock.scale,
            height: f64::from(area.height()) / dock.scale,
        };
        let most = centred(area, room.most(&sizes), dock.scale);
        let solid = crate::tone::solid_look();
        if solid.is_none() {
            read_behind(opening, most, dock.scale);
        }
        // Solid, it looks the same whatever is behind it.
        took.toned = solid.map(|_| 0);
        let look = solid.or(self.last_look).unwrap_or_else(|| GlassLook {
            dark: crate::tone::current().is_dark(),
            guard: 0,
        });
        self.open = Some(Open {
            list,
            kept,
            pictures,
            look,
            room,
            picture: room.picture(&sizes),
            rows: Rows::default(),
            first: 0,
            width: 0.0,
            rested: popup::pointer(),
            pointed: false,
            at,
            opening,
            took,
            revealed: false,
            alt_up: false,
            pending: None,
            late_icons: Vec::new(),
            moved: 0,
        });
        // Told first: the page lays the cards out while the window gets ready,
        // and how large that is changes nothing for them.
        self.publish();
        let told = ms(at.elapsed());
        popup::veil(self.hwnd);
        if let Err(err) = popup::place(self.hwnd, most) {
            warn!(%err, "switcher: could not place the window");
        }
        popup::show(self.hwnd);
        popups::blur(true);
        if let Some(open) = self.open.as_mut() {
            open.took.told = told;
            open.took.window = ms(at.elapsed());
        }
    }

    /// The screen behind the switcher of `opening`, at `rect`, was read. In
    /// another look than the guess the page draws it once more before any of
    /// it shows.
    fn toned(&mut self, opening: u32, rect: Rect, seen: crate::tone::Seen) {
        let open = self.open.as_mut();
        let Some(open) = open.filter(|open| open.opening == opening && open.took.toned.is_none())
        else {
            return;
        };
        // Solid since: nothing behind it counts any more.
        let look =
            crate::tone::solid_look().unwrap_or_else(|| crate::tone::take(rect, "switcher", seen));
        open.took.toned = Some(ms(open.at.elapsed()));
        self.last_look = Some(look);
        if open.look != look {
            open.look = look;
            open.took.relooked = true;
            // What is laid out by now is in the look of before.
            open.pending = None;
            self.publish();
        } else if let Some(laid) = open.pending.take() {
            self.reveal(laid);
        }
    }

    /// Tells the UI what to show now.
    fn publish(&mut self) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        self.seq = self.seq.wrapping_add(1);
        open.lay_out();
        set_shown(Some(open.view(self.seq)));
    }

    fn reveal(&mut self, laid: Laid) {
        let (seq, size_dip) = (laid.seq, laid.size);
        if seq != self.seq || !(size_dip.0.is_finite() && size_dip.1.is_finite()) {
            return;
        }
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if open.took.toned.is_none() {
            open.pending = Some(laid);
            return;
        }
        open.took.ready.get_or_insert(ms(open.at.elapsed()));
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
        if !open.revealed && !kaleo_core::win::shortcut_keys::switcher_shown(open.opening) {
            // Windows has the keys, or Alt is up: what closes this one is on
            // its way here, and nothing of it shows until then.
            info!(
                queued_ms = open.took.queued,
                listed_ms = open.took.listed,
                claimed_ms = open.took.claimed,
                told_ms = open.took.told,
                window_ms = open.took.window,
                toned_ms = open.took.toned.unwrap_or_default(),
                laid_out_ms = open.took.laid_out.unwrap_or_default(),
                page_ms = open.took.page,
                relooked = open.took.relooked,
                now_ms = ms(open.at.elapsed()),
                "shortcuts: Alt+Tab was laid out too late to show"
            );
            return;
        }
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
            // The pointer may have moved while nothing was on screen.
            open.rested = popup::pointer();
            open.revealed = true;
            popup::run_after(self.hwnd, LET_GO_TIMER, LOOK_AT_ALT, Some(look_at_alt));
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
            // All in ms after the Tab, but for the page's own.
            info!(
                seq,
                cards = laid.boxes.len(),
                queued_ms = open.took.queued,
                listed_ms = open.took.listed,
                claimed_ms = open.took.claimed,
                told_ms = open.took.told,
                window_ms = open.took.window,
                toned_ms = open.took.toned.unwrap_or_default(),
                laid_out_ms = open.took.laid_out.unwrap_or_default(),
                page_ms = open.took.page,
                relooked = open.took.relooked,
                ready_ms = open.took.ready.unwrap_or_default(),
                due_ms,
                placed_ms,
                shown_ms,
                shadow_ms,
                pictures = open.pictures.len(),
                pictures_ms = ms(open.at.elapsed()),
                "shortcuts: Alt+Tab shown"
            );
        }
        let late = std::mem::take(&mut open.late_icons);
        let more = lost || !late.is_empty();
        for (id, url) in late {
            if let Some(kept) = open.kept.get_mut(&id) {
                kept.icon = Some(url);
            }
        }
        if more {
            // Boxes without a picture take the icon.
            self.publish();
        }
    }

    fn point(&mut self, id: &str, down: bool) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let moved = open.pointed || down || {
            let scale = crate::dock::geometry().map_or(1.0, |dock| dock.scale);
            let (now, from) = (popup::pointer(), open.rested);
            let slop = to_px(SLOP, scale);
            (now.0 - from.0).abs().max((now.1 - from.1).abs()) >= slop
        };
        let was = (open.list.selected_at(), open.pointed);
        if moved && open.list.point(id) {
            open.pointed = true;
            if (open.list.selected_at(), true) != was {
                self.publish();
            }
        }
    }

    fn press(&mut self, id: &str) {
        let Some(open) = self.open.as_ref() else {
            return;
        };
        if !open.kept.contains_key(id) {
            return;
        }
        info!(
            moved = open.moved,
            "shortcuts: Alt+Tab chose with the mouse"
        );
        kaleo_core::win::shortcut_keys::switcher_pressed();
        self.hide();
        crate::apps::focus_window(id);
    }

    /// A dialog's icon was read ([`read_icon`]).
    fn icon_came(&mut self, id: &str, url: String) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if !open.revealed {
            open.late_icons.push((id.to_owned(), url));
        } else if let Some(kept) = open.kept.get_mut(id) {
            kept.icon = Some(url);
            self.publish();
        }
    }

    /// Takes the windows the dock doesn't have any more off the card. With
    /// none left there is nothing to switch to.
    fn drop_closed(&mut self) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let Ok(known) = APPS.lock().map(|apps| {
            let windows = apps.iter().flat_map(|app| &app.windows);
            windows
                .map(|window| window.id.clone())
                .collect::<Vec<String>>()
        }) else {
            return;
        };
        let gone: Vec<String> = open
            .kept
            .keys()
            .filter(|id| !known.contains(id))
            .filter(|id| id.parse().ok().and_then(lone_dialog).is_none())
            .cloned()
            .collect();
        for id in &gone {
            open.list.close(id);
            open.kept.remove(id);
            open.pictures.remove(id);
        }
        if open.kept.is_empty() {
            self.hide();
        } else if !gone.is_empty() {
            open.rest();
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
        popup::stop_soon(self.hwnd, LET_GO_TIMER);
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
    /// The pointer rests where it is now, and has chosen nothing.
    fn rest(&mut self) {
        self.rested = popup::pointer();
        self.pointed = false;
    }

    /// Lays the windows the filter lets through out in rows, the chosen one
    /// in view.
    fn lay_out(&mut self) {
        let sizes: Vec<Size> = self
            .list
            .shown()
            .iter()
            .map(|window| self.kept.get(&window.id).and_then(|kept| kept.size))
            .collect();
        let filtering = !self.list.filter().is_empty();
        self.rows = self.room.rows(&sizes, self.picture, filtering, self.width);
        self.width = self.rows.width;
        self.first = self.rows.first(self.list.selected_at(), self.first);
    }

    /// What the UI shows: the rows in view.
    fn view(&self, seq: u32) -> SwitcherView {
        let shown = self.list.shown();
        let in_view = self.rows.rows.iter().skip(self.first);
        let rows: Vec<SwitcherRow> = in_view
            .take(self.rows.visible)
            .map(|row| {
                let items = row.clone().filter_map(|at| {
                    let window = shown.get(at)?;
                    let kept = self.kept.get(&window.id)?;
                    let (width, height) = *self.rows.pictures.get(at)?;
                    Some(SwitcherItem {
                        id: window.id.clone(),
                        title: window.title.clone(),
                        app: window.app.clone(),
                        icon: kept.icon.clone(),
                        picture: kept.pictured,
                        width: dip(width),
                        height: dip(height),
                    })
                });
                SwitcherRow {
                    from: count(row.start),
                    windows: items.collect(),
                }
            })
            .collect();
        SwitcherView {
            seq,
            rows,
            count: count(shown.len()),
            selected: count(self.list.selected_at()),
            pointed: self.pointed,
            filter: self.list.filter().to_owned(),
            total: count(self.kept.len()),
            width: dip(self.rows.width),
            picture: dip(self.picture),
            look: self.look,
        }
    }

    /// Draws each window's picture in the box the UI left for it, asking
    /// Windows for those not asked for yet, and takes the others off.
    /// `true`: Windows has no picture for a box, or none any more.
    fn draw_pictures(&mut self, hwnd: HWND, boxes: &[SwitcherBox], scale: f64) -> bool {
        let mut lost = false;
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
                if let Some(kept) = self.kept.get_mut(&space.id) {
                    lost |= std::mem::replace(&mut kept.pictured, false);
                }
            }
        }
        lost
    }
}

impl Picture {
    /// The live picture of the window `id` in `hwnd`, not drawn yet.
    fn of(hwnd: HWND, id: &str) -> Option<Self> {
        let source = hwnd_of(id.parse::<u64>().ok()?);
        let thumb = Thumbnail::register(hwnd, source)
            .inspect_err(|err| debug!(%err, "switcher: no picture of a window"))
            .ok()?;
        let size = thumb.picture_size(source)?;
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

fn count(windows: usize) -> u32 {
    u32::try_from(windows).unwrap_or(u32::MAX)
}

/// A size in whole DIP, as the rows have them.
fn dip(size: f64) -> u32 {
    // Never negative, and no larger than a screen.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = size.round() as u32;
    whole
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

/// [`LOOK_AT_ALT`] has passed, again and again until the switcher goes.
unsafe extern "system" fn look_at_alt(_hwnd: HWND, _msg: u32, _id: usize, _time: u32) {
    let up = !kaleo_core::win::shortcut_keys::alt_held();
    with_switcher(|switcher| {
        let Some(open) = switcher.open.as_mut() else {
            return;
        };
        if up && open.alt_up {
            warn!("shortcuts: Alt+Tab goes, Alt was let go unheard");
            switcher.hide();
        } else {
            open.alt_up = up;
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
