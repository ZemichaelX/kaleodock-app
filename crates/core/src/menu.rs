//! The dock's menus (Figma "App menu" 464:27614): their size and where
//! they open. Pure logic; the app shell shows them in a web view card.
//!
//! A menu opens where every part above the dock does
//! ([`crate::flyout::place`]): centred over its icon, the flyout gap off
//! the dock, slid along it to stay on the screen.

/// The card's width, padding, row height, heading height ("Recent": 8 px
/// above, a 14 px line, 4 px below) and divider (1 px with 4 px above and
/// below), in DIP.
pub const WIDTH_DIP: f64 = 256.0;
pub const PADDING_DIP: f64 = 8.0;
pub const ROW_DIP: f64 = 32.0;
pub const HEADING_DIP: f64 = 26.0;
pub const DIVIDER_DIP: f64 = 9.0;
/// The card's corner radius (Figma: 16), in DIP.
pub const RADIUS_DIP: f64 = 16.0;

/// One part of a menu, between dividers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub heading: bool,
    pub rows: usize,
}

/// The card's height in DIP for `parts` (empty parts are left out).
#[must_use]
pub fn height_dip(parts: &[Part]) -> f64 {
    let parts: Vec<&Part> = parts.iter().filter(|part| part.rows > 0).collect();
    let rows: usize = parts.iter().map(|part| part.rows).sum();
    let headings = parts.iter().filter(|part| part.heading).count();
    let dividers = parts.len().saturating_sub(1);
    #[allow(clippy::cast_precision_loss)] // A few dozen at most.
    let height = 2.0 * PADDING_DIP
        + rows as f64 * ROW_DIP
        + headings as f64 * HEADING_DIP
        + dividers as f64 * DIVIDER_DIP;
    height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_menu_is_as_tall_as_its_parts() {
        // Figma: Recent + 3 files, New window + Unpin, Close all: 252 px.
        let parts = [
            Part {
                heading: true,
                rows: 3,
            },
            Part {
                heading: false,
                rows: 2,
            },
            Part {
                heading: false,
                rows: 1,
            },
        ];
        assert!((height_dip(&parts) - 252.0).abs() < f64::EPSILON);
        // No recent files: that part and its divider go.
        let parts = [
            Part {
                heading: true,
                rows: 0,
            },
            Part {
                heading: false,
                rows: 2,
            },
        ];
        assert!((height_dip(&parts) - 80.0).abs() < f64::EPSILON);
    }
}
