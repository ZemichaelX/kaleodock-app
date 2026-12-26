//! Reads how the dock stands in Windows' order of windows
//! ([`crate::on_top`]). Reads only: nothing here moves a window, and no
//! window's title is asked for.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDPREV, GetWindow, GetWindowRect};

use super::apps;
use super::cover::is_topmost;
use super::monitor::from_win;
use crate::appbar::Rect;
use crate::on_top::{Above, Kind, Standing};

/// More windows above the dock than this are not looked at. The order can
/// change while it is walked, so the walk needs an end of its own.
const MOST: usize = 1024;

/// The windows above `hwnd`, the nearest first.
fn above(hwnd: HWND) -> impl Iterator<Item = HWND> {
    // SAFETY: a plain query; a stale handle ends the walk.
    let up = |hwnd: &HWND| unsafe { GetWindow(*hwnd, GW_HWNDPREV) }.ok();
    std::iter::successors(up(&hwnd), up)
        .take_while(|hwnd| !hwnd.is_invalid())
        .take(MOST)
}

fn place(hwnd: HWND) -> Option<Rect> {
    let mut at = RECT::default();
    // SAFETY: `at` is a valid out-pointer; Windows checks the handle.
    unsafe { GetWindowRect(hwnd, &raw mut at) }.ok()?;
    Some(from_win(at))
}

fn meets(hwnd: HWND, dock: Rect) -> bool {
    place(hwnd).is_some_and(|at| at.intersection(&dock).is_some())
}

/// How `dock` stands now. A few cheap questions for each window above it.
#[must_use]
pub fn standing(dock: HWND) -> Standing {
    let own = std::process::id();
    let at = place(dock).unwrap_or_default();
    Standing::of(
        is_topmost(dock),
        above(dock).map(|hwnd| {
            let kind = if is_topmost(hwnd) {
                Kind::Topmost
            } else if apps::window_pid(hwnd) == own {
                Kind::Ours
            } else {
                Kind::Plain
            };
            // Nearly all above are topmost: nothing more is asked of those.
            let plain = kind == Kind::Plain;
            Above {
                kind,
                shown: plain && apps::is_on_screen(hwnd),
                over_dock: plain && meets(hwnd, at),
            }
        }),
    )
}

/// Kaleo's own windows on the screen that lie over `dock`, the lowest
/// first, without `shadow` (the dock's own).
pub(super) fn own_windows_over(dock: HWND, shadow: Option<HWND>) -> Vec<HWND> {
    let own = std::process::id();
    let at = place(dock).unwrap_or_default();
    above(dock)
        .filter(|hwnd| {
            Some(*hwnd) != shadow
                && apps::window_pid(*hwnd) == own
                && is_topmost(*hwnd)
                && apps::is_on_screen(*hwnd)
                && meets(*hwnd, at)
        })
        .collect()
}
