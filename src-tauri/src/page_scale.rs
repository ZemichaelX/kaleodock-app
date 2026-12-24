//! Each page's scale on screen (`kaleo_core::page_scale`). The dock, the
//! Island, the desktop widgets, menus and popups keep the monitor's scale;
//! the license window, Settings and Kaleo's questions also grow with
//! Windows' text size.
//!
//! A web view left to itself follows the monitor and multiplies every page
//! by the text size (`RasterizationScale`), while our windows are sized
//! here. At a text size of 100% those two are the same and it is left to
//! itself; from the first other size on, the app sets every page's scale.

use std::sync::atomic::{AtomicBool, Ordering};

use kaleo_core::appbar::Rect;
use kaleo_core::page_scale;
use kaleo_core::win::{monitor, text_size};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow, WindowEvent};
use tracing::{info, warn};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller3;
use windows::Win32::Foundation::HWND;
use windows::core::Interface;

/// The app sets the pages' scales in this run.
static OURS: AtomicBool = AtomicBool::new(false);

/// The scale of the window `label` on a screen at `scale` whose work area
/// is `area`.
pub fn on(label: &str, scale: f64, area: Rect) -> f64 {
    page_scale::of(label, scale, text_size::now(), area)
}

/// The scale of the window `label` where it is now.
pub fn at(label: &str, hwnd: HWND) -> f64 {
    let scale = monitor::scale_for(hwnd);
    monitor::work_area_for(hwnd).map_or(scale, |area| on(label, scale, area))
}

/// Gives a window that was just made its page's scale, and keeps it right
/// on every screen it goes to.
pub fn follow<R: Runtime>(window: &WebviewWindow<R>) {
    apply(window);
    let same = window.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::ScaleFactorChanged { .. }) {
            apply(&same);
        }
    });
}

#[allow(clippy::float_cmp)] // Exactly 100%, as Windows says it.
fn ours() -> bool {
    if text_size::now() != 1.0 {
        OURS.store(true, Ordering::SeqCst);
    }
    OURS.load(Ordering::SeqCst)
}

/// Sets the page's scale for where the window is now.
pub fn apply<R: Runtime>(window: &WebviewWindow<R>) {
    if !ours() {
        return;
    }
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let scale = at(window.label(), hwnd);
    let label = window.label().to_owned();
    let told = window.with_webview(move |webview| {
        let set = webview
            .controller()
            .cast::<ICoreWebView2Controller3>()
            .and_then(|controller| {
                // SAFETY: a COM call on the live controller, on the UI
                // thread where `with_webview` runs this closure.
                unsafe { controller.SetShouldDetectMonitorScaleChanges(false) }?;
                // SAFETY: as above.
                unsafe { controller.SetRasterizationScale(scale) }
            });
        match set {
            Ok(()) => info!(label, scale, "page scale: set"),
            Err(err) => warn!(%err, label, "page scale: not set"),
        }
    });
    if let Err(err) = told {
        warn!(%err, "page scale: no page to tell");
    }
}

/// Follows Windows' text size while the app runs.
pub fn start(app: &AppHandle) {
    info!(text_size = text_size::now(), "page scale: starts");
    let app = app.clone();
    text_size::watch(move || windows_changed(&app));
}

/// Windows' settings changed: if the text size did, every page and the
/// windows that grow with it follow. Any thread.
pub fn windows_changed(app: &AppHandle) {
    if !text_size::changed() {
        return;
    }
    info!(
        text_size = text_size::now(),
        "page scale: the text size changed"
    );
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        for window in handle.webview_windows().values() {
            apply(window);
        }
        crate::license::text_size_changed();
        crate::settings_window::text_size_changed();
        crate::notifications::text_size_changed(&handle);
    });
}
