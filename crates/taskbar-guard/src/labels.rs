//! Windows' own labels that outlive the taskbar (KD-538).
//!
//! The Windows 11 taskbar shows a label for its buttons ("Start") in a small
//! window of its own. Explorer takes it away on the next move of the pointer
//! over the taskbar. Where the pointer rests on Start while the dock starts,
//! that move never comes once the taskbar is hidden, and the label stays on
//! the dock for as long as the pointer doesn't move. The dock hides that one
//! window with the taskbar. It stays Explorer's: the next label it needs, it
//! shows again, and nothing of it is kept.
//!
//! What tells a label from the taskbar's other windows (the Start menu, a
//! jump list, a flyout) is here, so it is tested on any OS; finding the
//! windows is in `windows::labels`.

/// A window's edges in physical pixels: left, top, right, bottom.
pub type Edges = [i32; 4];

/// How far from the taskbar a label may lie, in taskbars' thicknesses: it
/// sits just beside the taskbar, on the screen's side.
const NEAR: i32 = 1;

/// How tall (or wide, beside a vertical taskbar) a label may be, in quarters
/// of the taskbar's thickness. "Start" is 52 px beside a 48 px taskbar; the
/// smallest flyout or jump list is a good deal more.
const THICKEST_QUARTERS: i32 = 5;

/// How long a label may be, in taskbars' thicknesses.
const LONGEST: i32 = 8;

/// Whether `window` is one of the taskbar's own labels, left on screen when
/// the taskbar at `bar` was hidden: it lies along the taskbar, on it or just
/// beside it on the screen's side, and is no bigger than a label is.
#[must_use]
pub fn is_left_label(bar: Edges, window: Edges) -> bool {
    let [left, top, right, bottom] = bar;
    let (bar_long, bar_thick) = (right - left, bottom - top);
    if bar_long <= 0 || bar_thick <= 0 {
        return false;
    }
    if bar_long >= bar_thick {
        lies_beside(
            (left, top, right, bottom),
            (window[0], window[1], window[2], window[3]),
        )
    } else {
        // A taskbar at a side: the same, with the axes turned.
        lies_beside(
            (top, left, bottom, right),
            (window[1], window[0], window[3], window[2]),
        )
    }
}

/// [`is_left_label`] for a taskbar along the screen's width: `(start, near,
/// end, far)` with `near` its edge nearer the top.
fn lies_beside(bar: (i32, i32, i32, i32), window: (i32, i32, i32, i32)) -> bool {
    let (bar_start, bar_top, bar_end, bar_bottom) = bar;
    let (start, top, end, bottom) = window;
    let thick = bar_bottom - bar_top;
    let (long, high) = (end - start, bottom - top);
    if long <= 0 || high <= 0 {
        return false;
    }
    let along = start >= bar_start && end <= bar_end;
    let small = high * 4 <= thick * THICKEST_QUARTERS && long <= thick * LONGEST;
    // Above a taskbar at the bottom, or below one at the top; on it counts.
    let gap = if top + bottom <= bar_top + bar_bottom {
        bar_top - bottom
    } else {
        top - bar_bottom
    };
    let near = gap <= thick * NEAR && gap >= -thick;
    along && small && near
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 48 px taskbar along the bottom of a 1920 × 1080 screen.
    const BOTTOM: Edges = [0, 1032, 1920, 1080];

    #[test]
    fn the_start_label_seen_on_windows_is_one() {
        // Lane 3's red case: 68 × 52 at 483,963, in Explorer's process.
        assert!(is_left_label(BOTTOM, [483, 963, 551, 1015]));
    }

    #[test]
    fn the_start_menu_a_jump_list_and_a_flyout_are_not() {
        // The Start menu.
        assert!(!is_left_label(BOTTOM, [639, 288, 1281, 1020]));
        // A jump list.
        assert!(!is_left_label(BOTTOM, [400, 640, 720, 1020]));
        // The hidden icons, one row of them.
        assert!(!is_left_label(BOTTOM, [1500, 950, 1700, 1020]));
        // Twice a label's height.
        assert!(!is_left_label(BOTTOM, [483, 911, 551, 1015]));
    }

    #[test]
    fn a_label_far_from_the_taskbar_or_off_its_screen_is_not() {
        // Halfway up the screen.
        assert!(!is_left_label(BOTTOM, [483, 500, 551, 552]));
        // On the screen beside, past the taskbar's end.
        assert!(!is_left_label(BOTTOM, [1900, 963, 1968, 1015]));
        // A long strip, a window's title bar more than a label.
        assert!(!is_left_label(BOTTOM, [0, 963, 1000, 1015]));
    }

    #[test]
    fn a_label_on_the_taskbar_itself_is_one() {
        assert!(is_left_label(BOTTOM, [483, 1030, 551, 1078]));
    }

    #[test]
    fn a_taskbar_at_the_top_or_a_side_has_its_label_beside_it() {
        let top: Edges = [0, 0, 1920, 48];
        assert!(is_left_label(top, [483, 65, 551, 117]));
        assert!(!is_left_label(top, [483, 963, 551, 1015]));
        let left: Edges = [0, 0, 48, 1080];
        assert!(is_left_label(left, [65, 483, 117, 551]));
        assert!(!is_left_label(left, [1800, 483, 1852, 551]));
    }

    #[test]
    fn nothing_is_judged_against_an_empty_taskbar_or_window() {
        assert!(!is_left_label([0, 0, 0, 0], [483, 963, 551, 1015]));
        assert!(!is_left_label(BOTTOM, [483, 963, 483, 963]));
    }
}
