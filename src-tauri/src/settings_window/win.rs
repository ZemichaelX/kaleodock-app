//! The window: made when Settings is opened, gone when it is closed, so it
//! costs nothing in between. Like every window of ours it is frameless and
//! a click never activates it (docs/windows.md), so moving, minimising and
//! taking the keyboard are done here. Unlike the dock's popups it isn't
//! always on top: a page it opens in the browser comes in front.

use std::cell::RefCell;
use std::sync::{Mutex, Once, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use kaleo_core::appbar::Rect;
use kaleo_core::first_install;
use kaleo_core::page_scale;
use kaleo_core::win::shadow::SurfaceShadow;
use kaleo_core::win::{autostart, monitor, popup, theme, watch};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};
use tauri_specta::Event;
use tracing::{info, warn};
use windows::Win32::Foundation::HWND;

use super::{SettingChange, SettingsChanged, SettingsView, dock_size};

pub const LABEL: &str = "settings";
/// The window in DIP (Figma 653:47347), and the least it leaves free around
/// it on a small screen, where it is shorter and its page scrolls.
const WIDTH: f64 = 960.0;
const HEIGHT: f64 = 658.0;
const MARGIN: f64 = 12.0;
const RADIUS: f64 = 20.0;
/// How long the window waits for its page's first frame before it shows
/// anyway: one that opens late or empty can be seen, one that never opens
/// looks like a click that did nothing.
const SHOWN_WITHIN: Duration = Duration::from_secs(2);
/// The timer for that, on the window ("KDST").
const SHOW_TIMER: usize = 0x4B44_5354;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// One word to the page at a time, so that the last one it hears is what
/// was there last.
static TELLING: Mutex<()> = Mutex::new(());

/// What the open window needs on the main thread.
#[derive(Default)]
struct Open {
    shadow: SurfaceShadow,
    /// Where on the title bar the pointer took it, in DIP from the
    /// window's corner: a screen with another scale keeps the same spot.
    grip: Option<(f64, f64)>,
    /// When it was made.
    made: Option<Instant>,
    /// It has been on screen: a page that loads again (`recycle`) while
    /// the window is minimised doesn't bring it back. Until then it waits
    /// behind its veil (`popup::veil`).
    shown: bool,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

#[allow(clippy::cast_possible_truncation)] // A screen's pixels fit an i32.
fn px(dip: f64, scale: f64) -> i32 {
    (dip * scale).round() as i32
}

fn window() -> Option<(WebviewWindow, HWND)> {
    let window = APP.get()?.get_webview_window(LABEL)?;
    let hwnd = window.hwnd().ok()?;
    Some((window, hwnd))
}

/// Whether the window is Dark: as the user asked, and on Auto as the
/// wallpaper is, like the widgets. Not what lies behind it (KD-449): a white
/// window there made it Light over a dark wallpaper, and the Glass page says
/// "dark on a dark one". Its cover reads over anything (docs/architecture.md).
fn dark() -> bool {
    crate::glass::ask_dark().unwrap_or_else(|| crate::tone::current().is_dark())
}

/// The settings as they are now.
pub fn view() -> Option<SettingsView> {
    let settings = crate::settings_write::read()
        .inspect_err(|err| warn!(%err, "settings window: the file can't be read"))
        .ok()?;
    let clock = kaleo_core::win::clock::format();
    Some(SettingsView {
        dark: dark(),
        hide: settings.dock.hide.into(),
        island: settings.dock.island.into(),
        edge: settings.dock.edge.into(),
        size: settings.dock.size.into(),
        reserve: settings.dock.reserve_space,
        seconds: settings.dock.clock_seconds,
        locale: clock.locale,
        hour12: clock.hour12,
        alt_tab: settings.shortcuts.alt_tab,
        start_with_windows: autostart::is_on(),
        check_for_updates: settings.updates.check,
        glass: settings.glass.style.into(),
        tone: settings.glass.tone.into(),
        transparency: theme::transparency_on(),
        energy_saver: kaleo_core::win::power::battery_saver(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        commit: super::commit(),
    })
}

/// Tells the open window what is saved now. Reads the file: off the main
/// thread.
pub fn tell() {
    let Some(app) = APP.get() else {
        return;
    };
    if app.get_webview_window(LABEL).is_none() {
        return;
    }
    let _one = TELLING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(view) = view()
        && let Err(err) = SettingsChanged(view).emit_to(app, LABEL)
    {
        warn!(%err, "settings window: the page wasn't told");
    }
}

/// Windows' own settings changed, which the page also shows (light or dark
/// apps, transparency effects, energy saver): an open window is told.
pub fn windows_changed() {
    if OPEN.with_borrow(|open| open.made.is_some()) {
        tauri::async_runtime::spawn_blocking(tell);
    }
}

/// The wallpaper, a Scene's or the user's, gave the desk another tone: the
/// open window takes it. Main thread.
pub fn tone_changed() {
    if OPEN.with_borrow(|open| open.made.is_none()) {
        return;
    }
    info!(dark = dark(), "settings window: takes the desk's tone");
    crate::popup_blur::outdated(crate::popup_blur::SETTINGS);
    shade();
    tauri::async_runtime::spawn_blocking(tell);
}

/// Follows settings.json from the first time the window opens. The thread
/// sleeps until a file in the data folder changes.
fn follow_file() {
    static FOLLOW: Once = Once::new();
    FOLLOW.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("settings-window".into())
            .spawn(|| {
                if let Err(err) = watch::watch(&taskbar_guard::paths::data_dir(), tell) {
                    warn!(%err, "settings window: it shows what was saved when it opened");
                }
            });
        if let Err(err) = spawned {
            warn!(%err, "settings window: no thread to follow the file");
        }
    });
}

/// Applies and saves one setting. Main thread (`save_alt_tab` needs it).
pub fn change(app: &AppHandle, change: SettingChange) {
    info!(?change, "settings window: changed");
    match change {
        SettingChange::Hide(hide) => crate::dock::save_hide(app, hide.into()),
        SettingChange::Seconds(on) => crate::tray::save_seconds(on),
        SettingChange::AltTab(on) => crate::shortcut::save_alt_tab(on),
        // The dock follows the file for these four; it tells the Island.
        SettingChange::Island(island) => {
            crate::settings_write::change("dock: island", move |settings| {
                settings.dock.island = island.into();
            });
        }
        SettingChange::Edge(edge) => {
            crate::settings_write::change("dock: position", move |settings| {
                settings.dock.edge = edge.into();
            });
        }
        SettingChange::Size(size) => {
            crate::settings_write::change("dock: size", move |settings| {
                settings.dock.size = dock_size(size);
            });
        }
        SettingChange::Reserve(on) => {
            crate::settings_write::change("dock: keep windows clear", move |settings| {
                settings.dock.reserve_space = on;
            });
        }
        SettingChange::CheckForUpdates(on) => {
            crate::settings_write::change("updates: check", move |settings| {
                settings.updates.check = on;
            });
            if on {
                crate::update::turned_on();
            }
        }
        SettingChange::Glass(style) => crate::glass::choose_style(app, style.into()),
        SettingChange::Tone(tone) => crate::glass::choose_tone(app, tone.into()),
        SettingChange::StartWithWindows(on) => {
            // The user's own choice: no first install makes it any more.
            if let Err(err) = first_install::decided(&taskbar_guard::paths::data_dir()) {
                warn!(%err, "settings window: a first install is still marked");
            }
            if let Err(err) = autostart::set(on) {
                warn!(%err, on, "settings window: starting with Windows not changed");
            }
            // Not in the file, so the page hears of it from here.
            tauri::async_runtime::spawn_blocking(tell);
        }
    }
}

/// Opens the window, or brings it forward as it was.
pub fn open(app: &AppHandle) {
    open_page(app, None);
}

/// Opens the window at the widget library.
pub fn open_library(app: &AppHandle) {
    open_page(app, Some("widgets".to_owned()));
}

/// Opens the window at the Scenes.
pub fn open_scenes(app: &AppHandle) {
    open_page(app, Some("scenes".to_owned()));
}

/// Opened at About, where updates are.
pub fn open_about(app: &AppHandle) {
    open_page(app, Some("about".to_owned()));
}

/// `page` is a page's address, from this file only: it goes into a script.
///
/// A task of its own, never run where it is asked: a menu's choice arrives
/// inside the menu's own web view call, and a web view made in there is
/// never finished (WebView2 answers only once that call is over).
fn open_page(app: &AppHandle, page: Option<String>) {
    let _ = APP.set(app.clone());
    let handle = app.clone();
    let asked = Instant::now();
    crate::surfaces::on_main_when_free(app, move || {
        let Some((window, _)) = window() else {
            create(&handle, page.as_deref().unwrap_or("general"), asked);
            return;
        };
        let shown = OPEN.with_borrow(|open| open.shown);
        info!(
            page = page.as_deref().unwrap_or("as it was"),
            shown, "settings window: open already, sent to a page"
        );
        if let Some(page) = page {
            go_to(&window, page);
        }
        // Not shown yet: it shows once its page has drawn.
        if shown {
            come_forward();
        }
    });
}

/// Sends the open window to `page`. A script sent to a page has no answer
/// of its own, so it is asked for one: the address it has afterwards.
fn go_to(window: &WebviewWindow, page: String) {
    let script = format!("location.hash = \"{page}\"; location.hash");
    let answer = format!("\"#{page}\"");
    let asked = window.eval_with_callback(script, move |now| {
        if now == answer {
            info!(page, "settings window: at that page");
        } else {
            warn!(page, "settings window: it stays on its page");
        }
    });
    if let Err(err) = asked {
        warn!(%err, "settings window: the page can't be reached");
    }
}

/// The window's size on a screen with the work area `area`, at `scale`.
fn size(area: Rect, scale: f64) -> (i32, i32) {
    let margin = 2 * px(MARGIN, scale);
    (
        px(WIDTH, scale).min(area.width() - margin),
        px(HEIGHT, scale).min(area.height() - margin),
    )
}

/// Windows' text size changed: an open window grows or shrinks with it,
/// around its middle and never off its screen.
pub fn text_size_changed() {
    let Some((window, hwnd)) = window() else {
        return;
    };
    let (Some(area), Ok(at), Ok(was)) = (
        monitor::work_area_for(hwnd),
        window.outer_position(),
        window.inner_size(),
    ) else {
        return;
    };
    let was = Rect {
        left: at.x,
        top: at.y,
        right: at.x + i32::try_from(was.width).unwrap_or(0),
        bottom: at.y + i32::try_from(was.height).unwrap_or(0),
    };
    let (width, height) = size(area, crate::page_scale::at(LABEL, hwnd));
    let rect = page_scale::around(was, width, height, area);
    if let Err(err) = put(&window, rect) {
        warn!(%err, "settings window: not sized for the new text size");
    }
    shape();
}

fn put(window: &WebviewWindow, rect: Rect) -> tauri::Result<()> {
    let size = PhysicalSize::new(
        u32::try_from(rect.width()).unwrap_or(0),
        u32::try_from(rect.height()).unwrap_or(0),
    );
    window.set_position(PhysicalPosition::new(rect.left, rect.top))?;
    window.set_size(size)
}

/// The middle of the main screen's work area, at `scale`.
fn middle(area: Rect, scale: f64) -> Rect {
    let (width, height) = size(area, scale);
    let left = area.left + (area.width() - width) / 2;
    let top = area.top + (area.height() - height) / 2;
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn create(app: &AppHandle, page: &str, asked: Instant) {
    let Some((screen, scale)) = monitor::primary_monitor() else {
        warn!("settings window: no main screen");
        crate::apps::return_keyboard();
        return;
    };
    let area = monitor::work_area(screen).unwrap_or(screen);
    let scale = crate::page_scale::on(LABEL, scale, area);
    let rect = middle(area, scale);
    // Read before the window is there, so it isn't what is read.
    crate::tone::look_behind_toned(rect, scale, "settings", dark());
    let builder = crate::surfaces::builder(
        app,
        LABEL,
        &format!("index.html?view=settings#{page}"),
        "Kaleo Dock settings",
    )
    .always_on_top(false)
    .focused(true);
    let (window, hwnd) = match crate::surfaces::build(builder) {
        Ok(made) => made,
        Err(err) => {
            warn!(%err, "settings window: not made");
            // The menu it was chosen in kept the keyboard for it.
            crate::apps::return_keyboard();
            return;
        }
    };
    kaleo_core::win::apps::add_work_window(hwnd);
    OPEN.with_borrow_mut(|open| open.made = Some(Instant::now()));
    info!(page, ms = millis(asked), "settings window: made");
    window.on_window_event(|event| match event {
        // Another screen's scale, too: the window keeps its size in DIP.
        WindowEvent::Resized(_) => shape(),
        // Forward, or closed by any way there is: the shadow goes along.
        WindowEvent::Focused(true) => shade(),
        WindowEvent::Destroyed => OPEN.with_borrow_mut(|open| *open = Open::default()),
        _ => {}
    });
    if let Err(err) = put(&window, rect) {
        warn!(%err, "settings window: not placed");
    }
    if OPEN.with_borrow(|open| open.shown) {
        // The page was quicker than this.
        come_forward();
    } else {
        // On screen behind its veil, as the popups wait: a web view in a
        // hidden window may never paint, and the page says it has drawn
        // only once it was painted.
        popup::veil(hwnd);
        popup::show(hwnd);
        popup::run_after(hwnd, SHOW_TIMER, SHOWN_WITHIN, Some(show_late));
    }
    follow_file();
}

fn millis(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The page hasn't said it drew in time: the window shows as it is.
unsafe extern "system" fn show_late(hwnd: HWND, _msg: u32, id: usize, _time: u32) {
    popup::stop_soon(hwnd, id);
    if !OPEN.with_borrow(|open| open.shown) {
        warn!("settings window: shown before its page said it had drawn");
        reveal();
    }
}

/// Rounds the glass to the window's size as it is now, which lifts the
/// veil it waits behind: not before it shows.
fn shape() {
    if !OPEN.with_borrow(|open| open.shown) {
        return;
    }
    let Some((window, hwnd)) = window() else {
        return;
    };
    let Ok(size) = window.inner_size() else {
        return;
    };
    let (Ok(width), Ok(height)) = (i32::try_from(size.width), i32::try_from(size.height)) else {
        return;
    };
    let scale = crate::page_scale::at(LABEL, hwnd);
    // The blur first: Windows' glass shows only inside the shape it is
    // given once it is there (`backdrop::on`).
    crate::dock::popup_blur(hwnd);
    popup::round(hwnd, width, height, px(RADIUS, scale));
    // At rest it is seen whether that blur is one (KD-371).
    crate::popup_blur::ask_window(window.app_handle(), hwnd, crate::popup_blur::SETTINGS);
    shade();
}

/// Puts the shadow under the window where it is now, if it shows.
fn shade() {
    if !OPEN.with_borrow(|open| open.shown) {
        return;
    }
    let Some((window, hwnd)) = window() else {
        return;
    };
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    let rect = Rect {
        left: at.x,
        top: at.y,
        right: at.x + i32::try_from(size.width).unwrap_or(0),
        bottom: at.y + i32::try_from(size.height).unwrap_or(0),
    };
    let dark = dark();
    OPEN.with_borrow_mut(|open| {
        open.shadow
            .show(hwnd, rect, RADIUS, crate::page_scale::at(LABEL, hwnd), dark);
    });
}

/// The page drew: the window shows, with the keyboard.
pub fn drawn() {
    if !OPEN.with_borrow(|open| open.shown) {
        reveal();
    }
}

/// Lifts the veil, once: the window is on screen, with the keyboard.
fn reveal() {
    let Some((window, hwnd)) = window() else {
        return;
    };
    // `popup::show` put it on screen without tao knowing, so tao's first
    // `show` takes it off for a moment and puts it back. Behind the veil
    // nobody sees that; after it, the window would blink. Veiled here too:
    // the page can draw before `create` got to it.
    popup::veil(hwnd);
    if let Err(err) = window.show() {
        warn!(%err, "settings window: not shown");
    }
    popup::stop_soon(hwnd, SHOW_TIMER);
    let made = OPEN.with_borrow_mut(|open| {
        open.shown = true;
        open.made
    });
    shape();
    come_forward();
    info!(ms = made.map(millis), "settings window: shown");
}

/// A press on the window. Windows says whether it is in front: the page's
/// own word (`document.hasFocus`) stays yes after another window came over
/// it, and the press then left Settings behind (KD-668).
pub fn pressed() {
    if window().is_some_and(|(_, hwnd)| !popup::is_front(hwnd)) {
        come_forward();
    }
}

/// Shows the window if it was minimised, and gives it the keyboard.
pub fn come_forward() {
    let Some((window, hwnd)) = window() else {
        return;
    };
    if let Err(err) = window.show() {
        warn!(%err, "settings window: not shown");
    }
    if !popup::take_foreground(hwnd) {
        warn!("settings window: Windows kept the keyboard elsewhere");
    }
    let webview: &tauri::Webview = window.as_ref();
    if let Err(err) = webview.set_focus() {
        warn!(%err, "settings window: the page could not take the keyboard");
    }
    shade();
}

/// The title bar's drag: the window follows the pointer from where it took
/// hold (Windows' own move loop is refused for every window of ours).
pub fn drag(start: bool) {
    let Some((window, hwnd)) = window() else {
        return;
    };
    let scale = crate::page_scale::at(LABEL, hwnd);
    let (x, y) = popup::pointer();
    if start {
        let grip = window
            .outer_position()
            .ok()
            .map(|at| (f64::from(x - at.x) / scale, f64::from(y - at.y) / scale));
        OPEN.with_borrow_mut(|open| open.grip = grip);
        return;
    }
    let Some((grip_x, grip_y)) = OPEN.with_borrow(|open| open.grip) else {
        return;
    };
    let to = PhysicalPosition::new(x - px(grip_x, scale), y - px(grip_y, scale));
    if let Err(err) = window.set_position(to) {
        warn!(%err, "settings window: not moved");
    }
    shade();
}

pub fn minimise() {
    let Some((window, _)) = window() else {
        return;
    };
    OPEN.with_borrow(|open| open.shadow.hide());
    if let Err(err) = window.hide() {
        warn!(%err, "settings window: not minimised");
    }
}

pub fn close() {
    if let Some((window, _)) = window()
        && let Err(err) = window.destroy()
    {
        warn!(%err, "settings window: not closed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(width: i32, height: i32) -> Rect {
        Rect {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }

    #[test]
    fn the_window_sits_in_the_middle_at_its_size() {
        let rect = middle(area(1920, 1010), 1.0);
        assert_eq!((rect.width(), rect.height()), (960, 658));
        assert_eq!((rect.left, rect.top), (480, 176));
        let rect = middle(area(2880, 1700), 1.5);
        assert_eq!((rect.width(), rect.height()), (1440, 987));
    }

    #[test]
    fn a_small_screen_keeps_a_margin() {
        let rect = middle(area(1366, 700), 1.25);
        assert_eq!((rect.width(), rect.height()), (1200, 670));
        assert_eq!((rect.left, rect.top), (83, 15));
    }
}
