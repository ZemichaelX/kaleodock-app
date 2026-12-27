//! Finds Windows' own labels left on screen by the hidden taskbar and hides
//! them (KD-538). What a label is: [`crate::labels`].

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{PCWSTR, w};

use super::{primary_taskbar, show_async};
use crate::labels::{Edges, is_left_label};

/// No PC has this many of the taskbar's windows at once; the walk ends here
/// all the same.
const MOST: usize = 64;

/// Hides the labels of the primary taskbar that are on screen, in
/// Explorer's own process, beside the taskbar, and not in front. Only asks:
/// the hide is posted to Explorer. Returns how many were asked.
#[must_use]
pub fn hide_left_labels() -> usize {
    let Some(bar) = primary_taskbar() else {
        return 0;
    };
    let (Some(bar_edges), Some(explorer)) = (edges(bar), process_of(bar)) else {
        return 0;
    };
    // SAFETY: takes no arguments.
    let front = unsafe { GetForegroundWindow() };
    let mut hidden = 0;
    let mut after: Option<HWND> = None;
    for _ in 0..MOST {
        // SAFETY: plain window lookup among the top-level windows; the class
        // name is a static literal.
        let next =
            unsafe { FindWindowExW(None, after, w!("Xaml_WindowedPopupClass"), PCWSTR::null()) };
        let Ok(window) = next else { break };
        if window.is_invalid() {
            break;
        }
        after = Some(window);
        // SAFETY: accepts any handle, even a stale one.
        let visible = unsafe { IsWindowVisible(window) }.as_bool();
        let label = window != front
            && visible
            && process_of(window) == Some(explorer)
            && edges(window).is_some_and(|window| is_left_label(bar_edges, window));
        if label {
            show_async(window, false);
            hidden += 1;
        }
    }
    hidden
}

fn edges(window: HWND) -> Option<Edges> {
    let mut rect = RECT::default();
    // SAFETY: accepts any handle and writes to `rect`, which outlives the
    // call.
    unsafe { GetWindowRect(window, &raw mut rect) }.ok()?;
    Some([rect.left, rect.top, rect.right, rect.bottom])
}

fn process_of(window: HWND) -> Option<u32> {
    let mut process = 0;
    // SAFETY: accepts any handle and writes to `process`, which outlives
    // the call.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    (process != 0).then_some(process)
}
