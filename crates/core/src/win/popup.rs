//! A borderless helper window that floats over everything without ever
//! taking focus or showing in Alt+Tab: the window previews. Also closes a
//! menu left open on one of our windows.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, KillTimer, PostMessageW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TIMERPROC, WM_CANCELMODE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use windows::core::{BOOL, s, w};

use crate::appbar::Rect;

/// Runs `run` from this thread's message loop as soon as the message being
/// handled now is done: a zero-delay timer on `hwnd` (ours), whose
/// callback must call [`stop_soon`]. For work that can't happen inside a
/// callback Windows makes from the middle of other work, such as a
/// low-level hook, where the app's state may still be in use.
pub fn run_soon(hwnd: HWND, id: usize, run: TIMERPROC) {
    // SAFETY: a timer on our own window; `run` is called by the message
    // loop's DispatchMessage, never from inside this call.
    unsafe { SetTimer(Some(hwnd), id, 0, run) };
}

/// Ends a [`run_soon`] timer, from its callback.
pub fn stop_soon(hwnd: HWND, id: usize) {
    // SAFETY: our own timer on our own window.
    let _ = unsafe { KillTimer(Some(hwnd), id) };
}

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

/// Clips `hwnd` (ours) to a rounded rectangle of `width` x `height` with
/// corners of `radius`, all in physical pixels: the blur behind it and its
/// content stop at the card's rounded edge. Call it again after a resize.
pub fn round(hwnd: HWND, width: i32, height: i32, radius: i32) {
    let diameter = 2 * radius.max(0);
    // SAFETY: plain values; the region is handed to the window below.
    let region = unsafe { CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter) };
    if region.is_invalid() {
        return;
    }
    // SAFETY: on success the window owns `region` and frees it; Windows
    // checks the handle.
    if unsafe { SetWindowRgn(hwnd, Some(region), true) } == 0 {
        // SAFETY: not taken by the window, so still ours to free.
        let _ = unsafe { windows::Win32::Graphics::Gdi::DeleteObject(region.into()) };
    }
}

/// `WINDOWCOMPOSITIONATTRIBDATA` and `ACCENT_POLICY` from user32: not in
/// the Windows SDK headers, stable since Windows 10 and used the same way
/// by many shell tools.
#[repr(C)]
struct CompositionData {
    attribute: u32,
    data: *mut c_void,
    size: usize,
}

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient: u32,
    animation: u32,
}

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_BLURBEHIND: u32 = 3;

type SetWindowCompositionAttribute = unsafe extern "system" fn(HWND, *mut CompositionData) -> BOOL;

/// Blurs what is behind `hwnd` (ours, transparent), as the shell does for
/// its own flyouts. Unlike Windows 11's system backdrops it stays on while
/// the window is inactive, which a window that never takes focus always
/// is. Lasts as long as the window; nothing is changed in Windows.
/// Returns `false` where Windows doesn't offer it.
pub fn blur_behind(hwnd: HWND) -> bool {
    // SAFETY: user32 is loaded in every GUI process; no reference is kept.
    let Ok(user32) = (unsafe { GetModuleHandleW(w!("user32.dll")) }) else {
        return false;
    };
    // SAFETY: a valid module and a NUL-terminated name.
    let Some(found) = (unsafe { GetProcAddress(user32, s!("SetWindowCompositionAttribute")) })
    else {
        return false;
    };
    // SAFETY: user32's export has this signature (BOOL (HWND,
    // WINDOWCOMPOSITIONATTRIBDATA*)) on every Windows version that has it.
    let set: SetWindowCompositionAttribute = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, SetWindowCompositionAttribute>(
            found,
        )
    };
    let mut policy = AccentPolicy {
        state: ACCENT_ENABLE_BLURBEHIND,
        flags: 0,
        gradient: 0,
        animation: 0,
    };
    let mut data = CompositionData {
        attribute: WCA_ACCENT_POLICY,
        data: std::ptr::from_mut(&mut policy).cast(),
        size: std::mem::size_of::<AccentPolicy>(),
    };
    // SAFETY: `data` and the policy it points to outlive the call.
    unsafe { set(hwnd, &raw mut data) }.as_bool()
}
