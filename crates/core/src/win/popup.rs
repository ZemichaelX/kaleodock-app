//! A borderless helper window that floats over everything without ever
//! taking focus or showing in Alt+Tab: the window previews. Also closes a
//! menu left open on one of our windows.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, PostMessageW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CANCELMODE, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::appbar::Rect;

/// Makes `hwnd` (ours) a tool window that clicks don't activate.
pub fn make_popup(hwnd: HWND) {
    // SAFETY: reading the extended style of our own window.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    let add = isize::try_from(WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0).unwrap_or_default();
    let remove = isize::try_from(WS_EX_APPWINDOW.0).unwrap_or_default();
    // SAFETY: writing the extended style of our own window.
    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (style | add) & !remove) };
}

/// Moves and sizes `hwnd` to `rect` (physical pixels), above other windows.
///
/// # Errors
/// Windows refused the move (the window is gone).
pub fn place(hwnd: HWND, rect: Rect) -> windows::core::Result<()> {
    // SAFETY: plain values; Windows checks the handle.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOACTIVATE,
        )
    }
}

/// Shows `hwnd` without taking focus from the app in front.
pub fn show(hwnd: HWND) {
    // SAFETY: plain values; Windows checks the handle.
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
}

pub fn hide(hwnd: HWND) {
    // SAFETY: plain values; Windows checks the handle.
    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
}

/// Closes a menu open on `hwnd` (ours), from any thread. An open menu runs
/// its own loop on the main thread, and the app can't finish quitting
/// until that loop ends.
pub fn cancel_menus(hwnd: HWND) {
    // SAFETY: posts a plain message; Windows checks the handle.
    let _ = unsafe { PostMessageW(Some(hwnd), WM_CANCELMODE, WPARAM(0), LPARAM(0)) };
}
