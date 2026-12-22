//! The window: made when Settings is opened, gone when it is closed, so it
//! costs nothing in between. Like every window of ours it is frameless and
//! a click never activates it (docs/windows.md), so moving, minimising and
//! taking the keyboard are done here. Unlike the dock's popups it isn't
//! always on top: a page it opens in the browser comes in front.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Once, OnceLock};

use kaleo_core::appbar::Rect;
use kaleo_core::settings::SettingsStore;
use kaleo_core::win::shadow::SurfaceShadow;
use kaleo_core::win::{autostart, monitor, popup, watch};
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

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The tone picked for the open window.
static DARK: AtomicBool = AtomicBool::new(false);

/// What the open window needs on the main thread.
#[derive(Default)]
struct Open {
    shadow: SurfaceShadow,
    /// Where on the title bar the pointer took it, in DIP from the
    /// window's corner: a screen with another scale keeps the same spot.
    grip: Option<(f64, f64)>,
    /// It has been on screen: a page that loads again (`recycle`) while
    /// the window is minimised doesn't bring it back.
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

/// The settings as they are in the file now.
pub fn view() -> Option<SettingsView> {
    let store = SettingsStore::in_dir(&taskbar_guard::paths::data_dir());
    let settings = store
        .read()
        .inspect_err(|err| warn!(%err, "settings window: the file can't be read"))
        .ok()?;
    Some(SettingsView {
        dark: DARK.load(Ordering::SeqCst),
        hide: settings.dock.hide.into(),
        size: settings.dock.size.into(),
        reserve: settings.dock.reserve_space,
        seconds: settings.dock.clock_seconds,
        alt_tab: settings.shortcuts.alt_tab,
        start_with_windows: autostart::is_on(),
        check_for_updates: settings.updates.check,
        version: env!("CARGO_PKG_VERSION").to_owned(),
    })
}

/// Tells the open window what is saved now. Reads the file: off the main
/// thread.
fn tell() {
    let Some(app) = APP.get() else {
        return;
    };
    if app.get_webview_window(LABEL).is_none() {
        return;
    }
    if let Some(view) = view()
        && let Err(err) = SettingsChanged(view).emit_to(app, LABEL)
    {
        warn!(%err, "settings window: the page wasn't told");
    }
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
        // The dock follows the file for these two.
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
        SettingChange::StartWithWindows(on) => {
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

/// Opens the widget library at a widget that waits for space, its Place
/// button ready for the keyboard. In the address, so a window that is only
/// now being made can't miss it.
pub fn open_waiting(app: &AppHandle, id: u32) {
    open_page(app, Some(format!("widgets/{id}")));
}

/// `page` is a page's address, from this file only: it goes into a script.
fn open_page(app: &AppHandle, page: Option<String>) {
    let _ = APP.set(app.clone());
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some((window, _)) = window() else {
            create(&handle, page.as_deref().unwrap_or("general"));
            return;
        };
        if let Some(page) = page
            && let Err(err) = window.eval(format!("location.hash = \"{page}\""))
        {
            warn!(%err, page, "settings window: it stays on its page");
        }
        come_forward();
    });
}

/// The middle of the main screen's work area, at `scale`.
fn middle(area: Rect, scale: f64) -> Rect {
    let margin = 2 * px(MARGIN, scale);
    let width = px(WIDTH, scale).min(area.width() - margin);
    let height = px(HEIGHT, scale).min(area.height() - margin);
    let left = area.left + (area.width() - width) / 2;
    let top = area.top + (area.height() - height) / 2;
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn create(app: &AppHandle, page: &str) {
    let Some((screen, scale)) = monitor::primary_monitor() else {
        warn!("settings window: no main screen");
        return;
    };
    let rect = middle(monitor::work_area(screen).unwrap_or(screen), scale);
    // Read before the window is there, so it isn't what is read.
    let look = crate::tone::look_behind(rect, scale, "settings");
    DARK.store(look.dark, Ordering::SeqCst);
    let builder = crate::surfaces::builder(
        app,
        LABEL,
        &format!("index.html?view=settings#{page}"),
        "Kaleo Dock settings",
    )
    .always_on_top(false)
    .focused(true);
    let window = match crate::surfaces::build(builder) {
        Ok((window, _)) => window,
        Err(err) => {
            warn!(%err, "settings window: not made");
            return;
        }
    };
    window.on_window_event(|event| match event {
        // Another screen's scale, too: the window keeps its size in DIP.
        WindowEvent::Resized(_) => shape(),
        // Forward, or closed by any way there is: the shadow goes along.
        WindowEvent::Focused(true) => shade(),
        WindowEvent::Destroyed => OPEN.with_borrow_mut(|open| *open = Open::default()),
        _ => {}
    });
    let size = PhysicalSize::new(
        u32::try_from(rect.width()).unwrap_or(0),
        u32::try_from(rect.height()).unwrap_or(0),
    );
    let placed = window
        .set_position(PhysicalPosition::new(rect.left, rect.top))
        .and_then(|()| window.set_size(size));
    if let Err(err) = placed {
        warn!(%err, "settings window: not placed");
    }
    shape();
    follow_file();
}

/// Rounds the glass to the window's size as it is now.
fn shape() {
    let Some((window, hwnd)) = window() else {
        return;
    };
    let Ok(size) = window.inner_size() else {
        return;
    };
    let (Ok(width), Ok(height)) = (i32::try_from(size.width), i32::try_from(size.height)) else {
        return;
    };
    let scale = monitor::scale_for(hwnd);
    popup::round(hwnd, width, height, px(RADIUS, scale));
    popup::blur_behind(hwnd);
    shade();
}

/// Puts the shadow under the window where it is now, if it shows.
fn shade() {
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
    let dark = DARK.load(Ordering::SeqCst);
    OPEN.with_borrow_mut(|open| {
        open.shadow
            .show(hwnd, rect, RADIUS, monitor::scale_for(hwnd), dark);
    });
}

/// The page drew: the window shows, with the keyboard.
pub fn drawn() {
    if !OPEN.with_borrow_mut(|open| std::mem::replace(&mut open.shown, true)) {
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
    let scale = monitor::scale_for(hwnd);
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
