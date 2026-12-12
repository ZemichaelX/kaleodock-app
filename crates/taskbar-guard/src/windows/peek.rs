//! Shows the restored, auto-hidden taskbar for a moment, so a user whose
//! dock just ended sees the taskbar is back. It moves the taskbar window to
//! where Explorer shows it on hover, then back where Explorer keeps it
//! hidden. The auto-hide setting is never touched, and if the user reaches
//! for the taskbar meanwhile, Explorer keeps it from then on.

use std::time::Duration;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::Shell::ABS_AUTOHIDE;
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSENDCHANGING,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};

use super::{appbar_state, primary_taskbar};
use crate::peek::{Bounds, shown_at};

/// Explorer slides the restored taskbar away on its own; wait for it to
/// settle before reading where it hides.
const SETTLE: Duration = Duration::from_millis(400);
/// A moved window reports its new place once Explorer's thread ran the move.
const MOVE_CHECK: Duration = Duration::from_millis(150);

/// What the peek did, for the watchdog's log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peek {
    /// Auto-hide is off or the taskbar is already on screen.
    NotNeeded,
    /// No taskbar, or it couldn't be read.
    NotShown,
    /// Explorer kept the taskbar where it was: `hidden`, not `shown_at`.
    Refused {
        hidden: Bounds,
        shown_at: (i32, i32),
        now: Option<Bounds>,
    },
    /// Shown, then hidden again.
    Shown,
    /// Shown; the user reached for it, or Explorer moved it, so Explorer
    /// hides it as usual.
    LeftToExplorer,
}

fn window_bounds(hwnd: HWND) -> Option<Bounds> {
    let mut rect = RECT::default();
    // SAFETY: GetWindowRect accepts any handle and writes to `rect`, which
    // outlives the call.
    unsafe { GetWindowRect(hwnd, &raw mut rect) }.ok()?;
    Some(bounds(rect))
}

fn monitor_bounds(hwnd: HWND) -> Option<Bounds> {
    // SAFETY: MonitorFromWindow accepts any handle; NEAREST always returns
    // a monitor.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or_default(),
        ..Default::default()
    };
    // SAFETY: `info` is a valid MONITORINFO with cbSize set, outliving the call.
    unsafe { GetMonitorInfoW(monitor, &raw mut info) }
        .as_bool()
        .then(|| bounds(info.rcMonitor))
}

fn bounds(rect: RECT) -> Bounds {
    Bounds {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

fn move_to(hwnd: HWND, left: i32, top: i32) {
    // SAFETY: the async form posts the move to Explorer's thread, so a hung
    // Explorer can't hang the watchdog; a stale handle only fails the call.
    // NOSENDCHANGING: the taskbar pins itself to its auto-hide place when
    // asked whether it may move; this moves it without asking.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            left,
            top,
            0,
            0,
            SWP_ASYNCWINDOWPOS | SWP_NOSENDCHANGING | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

fn cursor_inside(area: Bounds) -> bool {
    let mut point = POINT::default();
    // SAFETY: `point` outlives the call.
    unsafe { GetCursorPos(&raw mut point) }.is_ok_and(|()| area.contains(point.x, point.y))
}

/// Shows the primary taskbar for `show_for` if auto-hide keeps it off
/// screen, then lets it hide again. Blocks for about `show_for`.
#[must_use]
pub fn peek_primary(show_for: Duration) -> Peek {
    std::thread::sleep(SETTLE);
    let Some(taskbar) = primary_taskbar() else {
        return Peek::NotShown;
    };
    if appbar_state(taskbar) & ABS_AUTOHIDE == 0 {
        return Peek::NotNeeded;
    }
    let (Some(hidden), Some(monitor)) = (window_bounds(taskbar), monitor_bounds(taskbar)) else {
        return Peek::NotShown;
    };
    let Some((left, top)) = shown_at(hidden, monitor) else {
        return Peek::NotNeeded;
    };
    move_to(taskbar, left, top);
    std::thread::sleep(MOVE_CHECK);
    let now = window_bounds(taskbar);
    let Some(shown) = now.filter(|now| now.left == left && now.top == top) else {
        return Peek::Refused {
            hidden,
            shown_at: (left, top),
            now,
        };
    };
    std::thread::sleep(show_for);
    if window_bounds(taskbar) != Some(shown) || cursor_inside(shown) {
        return Peek::LeftToExplorer;
    }
    move_to(taskbar, hidden.left, hidden.top);
    Peek::Shown
}

/// Where the primary taskbar window is, and the monitor it is on.
#[must_use]
pub fn primary_bounds() -> Option<(Bounds, Bounds)> {
    let taskbar = primary_taskbar()?;
    Some((window_bounds(taskbar)?, monitor_bounds(taskbar)?))
}
