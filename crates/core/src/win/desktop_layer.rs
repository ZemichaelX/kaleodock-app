//! The desktop widgets' window: kept at the bottom of the window order,
//! above the wallpaper and the desktop icons and under every app, the way a
//! widget sits on the desktop. Nothing in Windows changes: the window only
//! answers for its own place in the order.
//!
//! Also Windows' calendar settings that the Date widget follows: the first
//! day of the week and how week 1 is counted (Settings > Time and language
//! > Language and region > Regional format).

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Globalization::{
    GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK, LOCALE_IFIRSTWEEKOFYEAR, LOCALE_IMEASURE,
    LOCALE_RETURN_NUMBER,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, WINDOWPOS, WM_NCDESTROY,
    WM_WINDOWPOSCHANGING,
};
use windows::core::PCWSTR;

use crate::appbar::Rect;

const SUBCLASS_ID: usize = 0x4b44_5744; // "KDWD"

/// Keeps `hwnd` (ours) at the bottom of the window order for as long as it
/// lives: any move that would raise it (a click, a show, another app's
/// reorder) lands it at the bottom instead.
///
/// # Errors
/// Windows refused the subclass (the window is gone).
pub fn keep_at_bottom(hwnd: HWND) -> windows::core::Result<()> {
    // SAFETY: the subclass procedure is a plain function that lives for the
    // program; it removes itself in WM_NCDESTROY.
    let attached = unsafe { SetWindowSubclass(hwnd, Some(bottom_proc), SUBCLASS_ID, 0) };
    if !attached.as_bool() {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// Moves and sizes `hwnd` to `rect` (physical pixels), at the bottom.
///
/// # Errors
/// Windows refused the move (the window is gone).
pub fn place(hwnd: HWND, rect: Rect) -> windows::core::Result<()> {
    // SAFETY: plain values; Windows checks the handle.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOACTIVATE,
        )
    }
}

unsafe extern "system" fn bottom_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => {
            // SAFETY: for WM_WINDOWPOSCHANGING, `lparam` points to the
            // WINDOWPOS Windows is about to apply, ours to change.
            let pos = unsafe { (lparam.0 as *mut WINDOWPOS).as_mut() };
            if let Some(pos) = pos
                && (pos.flags & SWP_NOZORDER).0 == 0
            {
                pos.hwndInsertAfter = HWND_BOTTOM;
            }
        }
        WM_NCDESTROY => {
            // SAFETY: last message the window gets: unhook.
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(bottom_proc), SUBCLASS_ID) };
        }
        _ => {}
    }
    // SAFETY: Windows passes our arguments through unchanged.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// How the user's regional format counts the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    /// 0 is Monday, 6 is Sunday (`LOCALE_IFIRSTDAYOFWEEK`).
    pub first_day: u8,
    /// Week 1 is the week with 1 January (0), the first full week (1) or
    /// the first week with four days (2) (`LOCALE_IFIRSTWEEKOFYEAR`).
    pub first_week: u8,
}

impl Default for Calendar {
    /// ISO 8601: weeks from Monday, week 1 has four days of the year.
    fn default() -> Self {
        Self {
            first_day: 0,
            first_week: 2,
        }
    }
}

/// Reads the user's calendar settings; ISO 8601 where Windows doesn't say.
#[must_use]
pub fn calendar() -> Calendar {
    let fallback = Calendar::default();
    Calendar {
        first_day: number(LOCALE_IFIRSTDAYOFWEEK)
            .filter(|day| *day <= 6)
            .unwrap_or(fallback.first_day),
        first_week: number(LOCALE_IFIRSTWEEKOFYEAR)
            .filter(|rule| *rule <= 2)
            .unwrap_or(fallback.first_week),
    }
}

/// Whether the user's region measures in US units: the Weather widget then
/// shows °F.
#[must_use]
pub fn fahrenheit() -> bool {
    number(LOCALE_IMEASURE) == Some(1)
}

/// A number setting of the user's default locale.
fn number(kind: u32) -> Option<u8> {
    let mut value = [0u16; 2];
    // SAFETY: a null name is the user's default locale; with
    // LOCALE_RETURN_NUMBER Windows writes one u32 into the two u16s.
    let written = unsafe {
        GetLocaleInfoEx(
            PCWSTR::null(),
            kind | LOCALE_RETURN_NUMBER,
            Some(&mut value),
        )
    };
    if written != 2 {
        return None;
    }
    let number = u32::from(value[0]) | (u32::from(value[1]) << 16);
    u8::try_from(number).ok()
}
