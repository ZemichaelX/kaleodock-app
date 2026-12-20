//! Every window the app makes comes from here (docs/windows.md). A web view
//! window starts from [`builder`]: no decorations, transparent, not
//! resizable, no minimise, maximise or close, always on top, hidden and
//! unfocused. [`build`] then makes its native window
//! frameless before it is ever shown (`kaleo_core::win::frameless`): no
//! caption, no sizing frame, no system menu, all client area, a hit test
//! that never names a frame, and a tool window that a click never
//! activates. Our plain Win32 windows (the shadows, the apps' message
//! window) call `frameless::adopt` the same way, right after they are
//! created.
//!
//! The window library gives an undecorated window a caption, a system menu
//! and an edge and only hides them; Windows then drew that frame on our
//! windows on a hit test, an activation change, a theme change or a region
//! change. A window made any other way would come back with those styles,
//! so nothing else in the app calls `WebviewWindowBuilder` directly.
//!
//! No window asks the window library to skip the taskbar: a tool window
//! never has a taskbar button, and the library's way (`ITaskbarList`,
//! again each time Explorer starts) calls into Explorer on the UI thread,
//! which an Explorer that is starting or stuck can hold up.

use kaleo_core::win::frameless;
use tauri::{Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracing::warn;
use windows::Win32::Foundation::HWND;

/// A web view window of ours, `page` loaded, titled `title` (what Narrator
/// reads), with every setting every window shares. Size, place and
/// callbacks are the caller's.
pub fn builder<'a, R: Runtime, M: Manager<R>>(
    manager: &'a M,
    label: impl Into<String>,
    page: &str,
    title: &str,
) -> WebviewWindowBuilder<'a, R, M> {
    WebviewWindowBuilder::new(manager, label, WebviewUrl::App(page.into()))
        .title(title)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .closable(false)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .theme(Some(crate::tone::window_theme()))
        .data_directory(crate::dock::webview_data_dir())
        .additional_browser_args(&crate::dock::browser_args())
}

/// Builds the window and makes it frameless. Returns it with its handle.
///
/// # Errors
/// The web view or its window could not be made.
pub fn build<R: Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'_, R, M>,
) -> tauri::Result<(WebviewWindow<R>, HWND)> {
    let window = builder.build()?;
    let hwnd = window.hwnd()?;
    if let Err(err) = frameless::adopt(hwnd) {
        warn!(%err, label = window.label(), "a window kept the frame Windows gave it");
        // Not a tool window, so it could get a taskbar button: the library
        // takes it off instead.
        if let Err(err) = window.set_skip_taskbar(true) {
            warn!(%err, label = window.label(), "a window may show on the taskbar");
        }
    }
    Ok((window, hwnd))
}
