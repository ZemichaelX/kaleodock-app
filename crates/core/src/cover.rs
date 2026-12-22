//! Whether anyone can see the desktop widgets: a window over all of them,
//! a locked session or a dark screen lets their page rest
//! (`win::cover` finds the window, `src-tauri/src/widgets.rs` acts on it).

use crate::appbar::Rect;
use crate::recycle::Sight;

/// How far short of the area's edge a window may end and still cover it:
/// a maximised window's frame is rounded to whole pixels.
const SHORT: i32 = 2;

/// Whether a window whose frame is `frame` hides all of `area`.
#[must_use]
pub fn hides(frame: Rect, area: Rect) -> bool {
    area.width() > 0
        && area.height() > 0
        && frame.left <= area.left + SHORT
        && frame.top <= area.top + SHORT
        && frame.right >= area.right - SHORT
        && frame.bottom >= area.bottom - SHORT
}

/// What was last said about the cover. The widgets come back the moment
/// they can be seen, and rest only once the windows have settled, so they
/// don't go while a window still grows over them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cover {
    covered: bool,
}

impl Cover {
    #[must_use]
    pub fn covered(self) -> bool {
        self.covered
    }

    /// A look found the area covered or not; `settled` when the windows
    /// have had time to finish moving. Returns the news, if it is any.
    pub fn look(&mut self, covered: bool, settled: bool) -> Option<bool> {
        if covered == self.covered || (covered && !settled) {
            return None;
        }
        self.covered = covered;
        Some(covered)
    }
}

/// What the widgets' page rests by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rest {
    /// The window is on screen: until then the page has a first frame to
    /// draw.
    pub shown: bool,
    /// Another window is over all of it.
    pub covered: bool,
    pub sight: Sight,
}

impl Rest {
    #[must_use]
    pub fn resting(self) -> bool {
        self.shown && (self.covered || self.sight.dark())
    }

    /// Why, for the log.
    #[must_use]
    pub fn why(self) -> &'static str {
        if self.sight.dark() {
            "the screen is dark"
        } else if self.covered {
            "a window covers them"
        } else {
            "in sight"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recycle::Change;

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    const AREA: Rect = rect(0, 0, 1920, 1032);

    #[test]
    fn a_maximised_or_full_screen_window_hides_the_desktop() {
        assert!(hides(AREA, AREA));
        assert!(hides(rect(0, 0, 1920, 1080), AREA), "full screen");
        assert!(hides(rect(-8, -8, 1928, 1040), AREA));
        assert!(hides(rect(1, 0, 1919, 1031), AREA), "rounded");
    }

    #[test]
    fn half_a_screen_or_another_monitor_does_not() {
        assert!(!hides(rect(0, 0, 960, 1032), AREA));
        assert!(!hides(rect(0, 0, 1920, 1000), AREA));
        assert!(!hides(rect(1920, 0, 3840, 1080), AREA));
        assert!(!hides(rect(0, 0, 0, 0), AREA));
        assert!(!hides(AREA, rect(0, 0, 0, 0)), "no area yet");
    }

    #[test]
    fn comes_back_at_once_and_rests_once_settled() {
        let mut cover = Cover::default();
        assert_eq!(cover.look(true, false), None);
        assert_eq!(cover.look(true, true), Some(true));
        assert_eq!(cover.look(true, true), None);
        assert_eq!(cover.look(false, false), Some(false));
        assert!(!cover.covered());
    }

    #[test]
    fn rests_while_covered_locked_or_dark_but_not_before_it_has_drawn() {
        let mut rest = Rest {
            covered: true,
            ..Rest::default()
        };
        assert!(!rest.resting(), "the first frame is still to come");
        rest.shown = true;
        assert!(rest.resting());
        rest.covered = false;
        assert!(!rest.resting());
        rest.sight = rest.sight.with(Change::Locked(true));
        assert!(rest.resting());
        rest.sight = rest.sight.with(Change::Locked(false));
        rest.sight = rest.sight.with(Change::Display(false));
        assert!(rest.resting());
        rest.sight = rest.sight.with(Change::Display(true));
        assert!(!rest.resting());
    }
}
