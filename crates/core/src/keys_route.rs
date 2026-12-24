//! Where F6 takes the keyboard: from the dock to the Island, then to each
//! desktop widget as they are read, and round again. Shift+F6 goes back.
//! What can't be seen is passed over; nothing comes to the front for it.

use crate::appbar::Rect;

/// Two widgets that start this close in height are in one row to the eye,
/// in DIP.
const ROW_DIP: i32 = 40;

/// A place the keyboard can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Dock,
    Island,
    /// The desktop widget of this number.
    Widget(u32),
}

/// What is out now, besides the dock.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Out {
    pub island: bool,
    /// Every widget as they are read, and whether any of it can be seen.
    pub widgets: Vec<(u32, bool)>,
}

/// Where F6 goes from `from`, or Shift+F6 (`back`). The dock is always
/// there, so with nothing else to see it stays.
#[must_use]
pub fn next(from: Place, back: bool, out: &Out) -> Place {
    let widgets = out
        .widgets
        .iter()
        .map(|(id, seen)| (Place::Widget(*id), *seen));
    let mut stops: Vec<(Place, bool)> = vec![(Place::Dock, true), (Place::Island, out.island)];
    stops.extend(widgets);
    // A widget that was just removed: on from the dock.
    let at = stops.iter().position(|(stop, _)| *stop == from);
    let at = at.unwrap_or(0);
    let round = |step: usize| {
        let way = if back { stops.len() - step } else { step };
        stops[(at + way) % stops.len()]
    };
    (1..stops.len())
        .map(round)
        .find(|(_, seen)| *seen)
        .map_or(Place::Dock, |(stop, _)| stop)
}

/// Widgets (number, left, top; in DIP) as they are read: row by row, each
/// from the left, whatever order they were added or moved in.
#[must_use]
pub fn in_reading_order(mut widgets: Vec<(u32, i32, i32)>) -> Vec<u32> {
    widgets.sort_by_key(|(_, _, y)| *y);
    let mut rows: Vec<Vec<(u32, i32, i32)>> = Vec::new();
    for widget in widgets {
        match rows.last_mut() {
            Some(row) if row.first().is_some_and(|top| widget.2 - top.2 < ROW_DIP) => {
                row.push(widget);
            }
            _ => rows.push(vec![widget]),
        }
    }
    for row in &mut rows {
        row.sort_by_key(|(_, x, _)| *x);
    }
    rows.into_iter().flatten().map(|(id, _, _)| id).collect()
}

/// Whether windows with these frames hide all of `area` between them.
#[must_use]
pub fn hidden_by(frames: &[Rect], area: Rect) -> bool {
    let mut left = vec![area];
    for frame in frames {
        left = left
            .into_iter()
            .flat_map(|part| without(part, *frame))
            .collect();
    }
    left.is_empty()
}

/// What is left of `part` with `frame` over it.
fn without(part: Rect, frame: Rect) -> Vec<Rect> {
    let (left, right) = (part.left.max(frame.left), part.right.min(frame.right));
    let (top, bottom) = (part.top.max(frame.top), part.bottom.min(frame.bottom));
    if left >= right || top >= bottom {
        return vec![part];
    }
    let parts = [
        Rect {
            bottom: top,
            ..part
        },
        Rect {
            top: bottom,
            ..part
        },
        Rect {
            top,
            bottom,
            right: left,
            ..part
        },
        Rect {
            top,
            bottom,
            left: right,
            ..part
        },
    ];
    let some = |rect: &Rect| rect.left < rect.right && rect.top < rect.bottom;
    parts.into_iter().filter(some).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Place::{Dock, Island, Widget};

    fn way(from: Place, back: bool, out: &Out) -> Vec<Place> {
        let mut way = vec![from];
        while way.len() < 9 {
            let next = next(way[way.len() - 1], back, out);
            if next == from {
                break;
            }
            way.push(next);
        }
        way
    }

    #[test]
    fn f6_goes_dock_island_widgets_and_round() {
        let out = Out {
            island: true,
            widgets: vec![(7, true), (3, true), (5, true)],
        };
        let there = [Dock, Island, Widget(7), Widget(3), Widget(5)];
        assert_eq!(way(Dock, false, &out), there);
        let back = [Dock, Widget(5), Widget(3), Widget(7), Island];
        assert_eq!(way(Dock, true, &out), back);
    }

    #[test]
    fn what_cannot_be_seen_is_passed_over() {
        let out = Out {
            island: false,
            widgets: vec![(7, false), (3, true), (5, false)],
        };
        assert_eq!(way(Dock, false, &out), [Dock, Widget(3)]);
        assert_eq!(way(Dock, true, &out), [Dock, Widget(3)]);
        // The keyboard was on one that a window has covered since.
        assert_eq!(next(Widget(7), false, &out), Widget(3));
        assert_eq!(next(Widget(7), true, &out), Dock);
        // Or on one that is gone.
        assert_eq!(next(Widget(9), false, &out), Widget(3));
        assert_eq!(next(Dock, false, &Out::default()), Dock);
        assert_eq!(next(Island, false, &Out::default()), Dock);
    }

    #[test]
    fn widgets_are_read_by_row_and_then_from_the_left() {
        let widgets = vec![
            (1, 900, 400),
            (2, 200, 19),
            (3, 0, 20),
            (4, 0, 404),
            (5, 400, 0),
        ];
        assert_eq!(in_reading_order(widgets), [3, 2, 5, 4, 1]);
        assert!(in_reading_order(Vec::new()).is_empty());
    }

    #[test]
    fn a_widget_is_covered_only_when_nothing_of_it_shows() {
        let rect = |left, top, right, bottom| Rect {
            left,
            top,
            right,
            bottom,
        };
        let widget = rect(100, 100, 264, 264);
        let left = rect(0, 0, 200, 400);
        let right = rect(200, 0, 400, 400);
        assert!(!hidden_by(&[], widget));
        assert!(!hidden_by(&[left], widget));
        assert!(hidden_by(&[left, right], widget), "two side by side");
        assert!(!hidden_by(&[left, rect(201, 0, 400, 400)], widget), "a gap");
        assert!(hidden_by(&[rect(100, 100, 264, 264)], widget));
        assert!(!hidden_by(&[rect(110, 110, 200, 200)], widget), "a hole");
        assert!(!hidden_by(&[rect(-1920, 0, 0, 1080)], widget));
    }
}
