//! Monitor geometry and DPI.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromRect, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::core::BOOL;

use crate::appbar::Rect;

#[must_use]
pub fn from_win(rect: RECT) -> Rect {
    Rect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

#[must_use]
pub fn to_win(rect: Rect) -> RECT {
    RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// The primary monitor (the one at 0,0): bounds in physical pixels and its
/// scale factor (1.0 = 96 DPI).
#[must_use]
pub fn primary_monitor() -> Option<(Rect, f64)> {
    // SAFETY: MonitorFromPoint takes values only and always returns a monitor
    // with MONITOR_DEFAULTTOPRIMARY.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `info` is initialised with its size and outlives the call.
    if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        return None;
    }
    let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
    // SAFETY: `monitor` is valid and both out-pointers live for the call.
    let scale = match unsafe {
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y)
    } {
        Ok(()) if dpi_x > 0 => f64::from(dpi_x) / 96.0,
        _ => 1.0,
    };
    Some((from_win(info.rcMonitor), scale))
}

/// The primary monitor's effective DPI now (96 at 100%), which follows the
/// scale set in Settings without signing out, unlike the system DPI.
#[must_use]
pub fn primary_dpi() -> u32 {
    // SAFETY: MonitorFromPoint takes values only and always returns a monitor
    // with MONITOR_DEFAULTTOPRIMARY.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
    // SAFETY: `monitor` is valid and both out-pointers live for the call.
    match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y) } {
        Ok(()) if dpi_x > 0 => dpi_x,
        _ => 96,
    }
}

/// The work area (the screen less the taskbar and docks that keep windows
/// clear) of the monitor `rect` is on, in physical pixels.
#[must_use]
pub fn work_area(rect: Rect) -> Option<Rect> {
    bounds(rect).map(|(_, work)| work)
}

/// The monitor `rect` is on (the one it overlaps most, or the nearest):
/// its bounds and its work area, in physical pixels.
#[must_use]
pub fn bounds(rect: Rect) -> Option<(Rect, Rect)> {
    let win = to_win(rect);
    // SAFETY: `win` outlives the call; with DEFAULTTONEAREST a monitor is
    // always returned.
    bounds_of(unsafe { MonitorFromRect(&raw const win, MONITOR_DEFAULTTONEAREST) })
}

/// The work area of the monitor a window is on, in physical pixels.
#[must_use]
pub fn work_area_for(hwnd: HWND) -> Option<Rect> {
    // SAFETY: any handle is accepted; with DEFAULTTONEAREST a monitor is
    // always returned.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    bounds_of(monitor).map(|(_, work)| work)
}

/// The bounds of the monitor a window is on, in physical pixels.
#[must_use]
pub fn bounds_for(hwnd: HWND) -> Option<Rect> {
    // SAFETY: any handle is accepted; with DEFAULTTONEAREST a monitor is
    // always returned.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    bounds_of(monitor).map(|(bounds, _)| bounds)
}

/// The bounds of every screen the desktop is on, in physical pixels.
#[must_use]
pub fn all() -> Vec<Rect> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, to: LPARAM) -> BOOL {
        // SAFETY: `to` is the list `all` passes below, alive for the whole
        // enumeration, and only this callback touches it meanwhile.
        let found = unsafe { &mut *(to.0 as *mut Vec<Rect>) };
        if let Some((bounds, _)) = bounds_of(monitor) {
            found.push(bounds);
        }
        BOOL::from(true)
    }
    let mut found: Vec<Rect> = Vec::new();
    // SAFETY: the callback only adds to `found`, which outlives the call.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(add),
            LPARAM(std::ptr::from_mut(&mut found) as isize),
        )
    };
    found
}

fn bounds_of(monitor: HMONITOR) -> Option<(Rect, Rect)> {
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).ok()?,
        ..Default::default()
    };
    // SAFETY: `info` is initialised with its size and outlives the call.
    if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        return None;
    }
    Some((from_win(info.rcMonitor), from_win(info.rcWork)))
}

/// Scale factor of the monitor the point `x`, `y` is on, or nearest to, as it
/// is now.
#[must_use]
pub fn scale_at(x: i32, y: i32) -> f64 {
    // SAFETY: takes values only and always returns a monitor.
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
    // SAFETY: `monitor` is valid and both out-pointers live for the call.
    match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y) } {
        Ok(()) if dpi_x > 0 => f64::from(dpi_x) / 96.0,
        _ => 1.0,
    }
}

/// Scale factor of the monitor a window is on (1.0 = 96 DPI).
#[must_use]
pub fn scale_for(hwnd: HWND) -> f64 {
    // SAFETY: GetDpiForWindow accepts any handle and returns 0 if invalid.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
}
