//! How many screen pixels one CSS pixel of a page takes: the monitor's
//! scale, times Windows' own text size (Settings, Accessibility) for the
//! windows a user reads and types in. The dock, the Island, the desktop
//! widgets, menus and popups keep the monitor's scale, as the Windows
//! taskbar does (owner, 2026-12-24, KD-144).
//!
//! Left to itself a web view multiplies every page by the text size, while
//! our windows are sized by the monitor's scale: at 150% the license window
//! lost its buttons.

use crate::appbar::Rect;

/// What a page that grows with the text size still needs of its screen,
/// margins included, in CSS pixels: past that it grows no further.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Least {
    width: f64,
    height: f64,
}

/// The windows that grow. Every other one keeps the monitor's scale.
fn least(window: &str) -> Option<Least> {
    let (width, height) = match window {
        // 440 wide and 12 clear at each side; what is too tall scrolls.
        "license" => (464.0, 344.0),
        // The sidebar and a page beside it.
        "settings" => (664.0, 344.0),
        // Kaleo's questions are toasts: 360 wide.
        "toast" => (384.0, 264.0),
        // The card of a slow start.
        "starting" => (320.0, 120.0),
        _ => return None,
    };
    Some(Least { width, height })
}

/// Whether `window`'s page grows with Windows' text size.
#[must_use]
pub fn grows(window: &str) -> bool {
    least(window).is_some()
}

/// `window`'s scale on a monitor at `scale` with the work area `area`,
/// while Windows' text size is `text` (1.0 to 2.25).
#[must_use]
pub fn of(window: &str, scale: f64, text: f64, area: Rect) -> f64 {
    let Some(least) = least(window) else {
        return scale;
    };
    let fits = |room: i32, needs: f64| f64::from(room) / (needs * scale);
    let most = fits(area.width(), least.width).min(fits(area.height(), least.height));
    scale * text.min(most).max(1.0)
}

/// A window that was at `was` and is `width` by `height` now: the same
/// middle, and all of it inside `area`.
#[must_use]
pub fn around(was: Rect, width: i32, height: i32, area: Rect) -> Rect {
    let (width, height) = (width.min(area.width()), height.min(area.height()));
    let left = was.left + (was.width() - width) / 2;
    let top = was.top + (was.height() - height) / 2;
    let left = left.clamp(area.left, area.right - width);
    let top = top.clamp(area.top, area.bottom - height);
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn screen(right: i32, bottom: i32) -> Rect {
        Rect {
            left: 0,
            top: 0,
            right,
            bottom,
        }
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn what_stands_on_the_desktop_keeps_the_monitor_s_scale() {
        for window in [
            "dock", "island", "widgets", "popup", "menu", "preview", "warm-up",
        ] {
            assert!(!grows(window), "{window}");
            for (scale, text) in [(1.0, 1.0), (1.25, 1.5), (1.5, 2.25)] {
                let now = of(window, scale, text, screen(1920, 1032));
                assert!(near(now, scale), "{window} {scale} {text}");
            }
        }
    }

    #[test]
    fn what_a_user_reads_grows_with_the_text_size() {
        for window in ["license", "settings", "toast", "starting"] {
            assert!(grows(window), "{window}");
            for text in [1.0, 1.25, 1.5, 2.0, 2.25] {
                let now = of(window, 1.0, text, screen(1920, 1032));
                assert!(near(now, text), "{window} {text}: {now}");
            }
        }
        // 1032 px take 344 CSS pixels at 300%, and no more than that.
        assert!(near(of("license", 1.5, 2.25, screen(1920, 1032)), 3.0));
    }

    #[test]
    fn a_window_that_changes_size_stays_where_it_is_and_on_its_screen() {
        let area = screen(1920, 1032);
        let middle = Rect {
            left: 480,
            top: 187,
            right: 1440,
            bottom: 845,
        };
        let grown = around(middle, 1440, 987, area);
        assert_eq!((grown.left, grown.width()), (240, 1440));
        assert_eq!((grown.top, grown.height()), (23, 987));
        // From a corner it moves in, and what is larger than the screen is cut to it.
        let corner = Rect {
            left: 1500,
            top: 700,
            right: 1900,
            bottom: 1000,
        };
        let grown = around(corner, 800, 600, area);
        assert_eq!((grown.right, grown.bottom), (1920, 1032));
        let all = around(corner, 4000, 4000, area);
        assert_eq!(all, area);
    }

    #[test]
    fn it_never_grows_past_its_screen_and_never_shrinks() {
        for window in ["license", "settings", "toast", "starting"] {
            for (width, height) in [
                (1920, 1032),
                (1366, 728),
                (1280, 680),
                (1024, 728),
                (720, 1240),
            ] {
                for scale in [1.0, 1.25, 1.5, 2.0] {
                    let mut last = scale;
                    for text in [1.0, 1.25, 1.5, 2.0, 2.25] {
                        let now = of(window, scale, text, screen(width, height));
                        let what = format!("{window} {width}x{height} {scale} {text}: {now}");
                        assert!(now >= last && now <= scale * text + 1e-9, "{what}");
                        let needs = least(window).map_or(0.0, |least| least.width);
                        assert!(
                            near(now, scale) || now * needs <= f64::from(width) + 1e-6,
                            "{what}"
                        );
                        last = now;
                    }
                }
            }
        }
    }
}
