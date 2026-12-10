//! After the dock ends unexpectedly with auto-hide on, the restored taskbar
//! is back but slid off the screen, and the screen's edge looks empty. The
//! watchdog shows it for a moment, at the place Explorer shows it on hover,
//! then puts it back where Explorer keeps it. The auto-hide setting is not
//! touched.

/// A window's or a monitor's rectangle, in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    #[must_use]
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Where the taskbar's top-left corner goes to be shown, flush with the
/// monitor's edge it hides behind, or `None` if it isn't off that edge
/// (shown already).
#[must_use]
pub fn shown_at(taskbar: Bounds, monitor: Bounds) -> Option<(i32, i32)> {
    let width = taskbar.right - taskbar.left;
    let height = taskbar.bottom - taskbar.top;
    if taskbar.bottom > monitor.bottom {
        Some((taskbar.left, monitor.bottom - height))
    } else if taskbar.top < monitor.top {
        Some((taskbar.left, monitor.top))
    } else if taskbar.right > monitor.right {
        Some((monitor.right - width, taskbar.top))
    } else if taskbar.left < monitor.left {
        Some((monitor.left, taskbar.top))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Bounds = Bounds {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1200,
    };

    #[test]
    fn a_hidden_taskbar_comes_up_flush_with_its_edge() {
        // Bottom, 60 px tall, hidden but for 2 px.
        let bottom = Bounds {
            left: 0,
            top: 1198,
            right: 1920,
            bottom: 1258,
        };
        assert_eq!(shown_at(bottom, MONITOR), Some((0, 1140)));
        let top = Bounds {
            left: 0,
            top: -58,
            right: 1920,
            bottom: 2,
        };
        assert_eq!(shown_at(top, MONITOR), Some((0, 0)));
        let left = Bounds {
            left: -58,
            top: 0,
            right: 2,
            bottom: 1200,
        };
        assert_eq!(shown_at(left, MONITOR), Some((0, 0)));
        let right = Bounds {
            left: 1918,
            top: 0,
            right: 1978,
            bottom: 1200,
        };
        assert_eq!(shown_at(right, MONITOR), Some((1860, 0)));
    }

    #[test]
    fn a_taskbar_on_screen_needs_nothing() {
        let shown = Bounds {
            left: 0,
            top: 1140,
            right: 1920,
            bottom: 1200,
        };
        assert_eq!(shown_at(shown, MONITOR), None);
        assert!(shown.contains(10, 1150));
        assert!(!shown.contains(10, 1200));
    }
}
