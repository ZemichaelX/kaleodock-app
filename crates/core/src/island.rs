//! The Island's pointer (docs/island-2.md, section 4; Figma "Island 2.0"
//! 729:74138). The Island's window is larger than the Island: its page
//! draws the surface and the shadow around it, and the surface grows when
//! the pointer rests on it. A click beside the surface must reach whatever
//! is under the window, so the window lets the pointer through, except
//! while the pointer is on the surface itself.
//!
//! Two parts take turns. While the pointer is elsewhere, the window lets
//! it through and a [`Sensor`] watches the surface's parts on screen.
//! When the pointer comes onto them, the window takes the pointer and the
//! page sees it.
//!
//! The window never keeps the pointer on the page's word alone. A page can
//! hang or reload, and a window that still took the pointer then would be
//! an unseen strip that eats clicks. So:
//!
//! - the window takes the pointer only while the pointer really is on the
//!   surface's parts: the caller reads where it is and says so with every
//!   event ([`Pointer::hit`], [`Pointer::sensed`]);
//! - while the window takes it, the sensor says the moment the pointer is
//!   anywhere but on the surface, before Windows gives that move or press
//!   to a window, and the window lets it through again first, without the
//!   page. So nothing of ours ever takes a press beside the surface, and
//!   no press is ever made up or sent again;
//! - a page that leaves (a reload) has no surface until it says so again
//!   ([`Pointer::reset`]).
//!
//! This file is the rule, with no Windows in it, so it is tested on any
//! OS. `src-tauri/src/island.rs` applies what it decides.

use crate::appbar::Rect;

/// Watches the pointer for the Island. The app gives the Island one.
pub trait Sensor {
    /// The Island's window lets the pointer through: watch `parts` (the
    /// surface, screen pixels) in place of anything watched before, and
    /// say when the pointer comes onto them, once.
    fn arm(&mut self, parts: &[Rect]);
    /// The Island's window takes the pointer, on `surface`: say the moment
    /// the pointer is anywhere else, and say it before Windows has given
    /// that move or press to a window, so the Island's window can let it
    /// through first. `around` is the rest of the Island's window, to
    /// watch as well in case the first way fails.
    fn guard(&mut self, surface: &[Rect], around: &[Rect]);
    /// Stop watching.
    fn disarm(&mut self);
    /// The app's UI thread did not answer for a while: whatever the sensor
    /// watches with may have been taken away meanwhile. Set it up again.
    fn restore(&mut self);
}

/// What the Island's window and its sensor should be doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hold {
    /// Nothing to press: the window lets the pointer through and nothing
    /// is watched.
    Through,
    /// The window lets the pointer through and the sensor watches these
    /// parts, the surface (screen pixels).
    Watching(Vec<Rect>),
    /// The pointer is on the surface: the window takes it, and the sensor
    /// says when the pointer is off `surface`; `around` is the rest of the
    /// window (both in screen pixels).
    Taking {
        surface: Vec<Rect>,
        around: Vec<Rect>,
    },
}

/// What a sensor event meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sensed {
    /// The pointer came onto the surface: the window takes it.
    Came,
    /// The pointer left the surface for the rest of the window: the window
    /// lets it through again.
    Left,
    /// A stale event: nothing changed.
    Nothing,
}

/// Who has the Island's pointer, from what the page, the sensor and the
/// pointer's own place say.
#[derive(Debug, Default)]
pub struct Pointer {
    /// The window on screen.
    frame: Option<Rect>,
    /// The surface's parts, in screen pixels. Empty: nothing shows.
    parts: Vec<Rect>,
    /// The pointer is on the surface, as last checked.
    on: bool,
    /// The window is on screen.
    shown: bool,
}

impl Pointer {
    /// The page's word: the surface covers `parts` (screen pixels) and the
    /// pointer is on it (`inside`) or not. `at` is where the pointer
    /// really is: the page's `inside` counts only while that is on the
    /// parts.
    pub fn hit(&mut self, parts: Vec<Rect>, inside: bool, at: (i32, i32)) -> Hold {
        self.parts = parts;
        self.on = inside && self.covers(at);
        self.hold()
    }

    /// The sensor says the pointer is at `at` (or is about to be: a move
    /// Windows has not given to a window yet). Watching the surface, that
    /// is the pointer arriving: the window takes it. While the window
    /// takes the pointer, it is the pointer leaving the surface: the
    /// window lets it through again.
    pub fn sensed(&mut self, at: (i32, i32)) -> (Hold, Sensed) {
        if !self.shown || self.parts.is_empty() {
            return (self.hold(), Sensed::Nothing);
        }
        let was = self.on;
        self.on = self.covers(at);
        let sensed = match (was, self.on) {
            (false, true) => Sensed::Came,
            (true, false) => Sensed::Left,
            _ => Sensed::Nothing,
        };
        (self.hold(), sensed)
    }

    /// The window was shown or hidden. Hidden, nothing takes or watches
    /// the pointer, and a pointer that was on the surface is forgotten.
    pub fn shown(&mut self, shown: bool) -> Hold {
        self.shown = shown;
        if !shown {
            self.on = false;
        }
        self.hold()
    }

    /// The window is at `frame` now (a new work area or scale), with the
    /// same parts at their new place. The pointer is not assumed to have
    /// moved with them.
    pub fn placed(&mut self, frame: Rect, parts: Vec<Rect>, at: (i32, i32)) -> Hold {
        self.frame = Some(frame);
        self.parts = parts;
        self.on = self.on && self.covers(at);
        self.hold()
    }

    /// The page left (it reloads, or went blank): it draws no surface
    /// until it says so again.
    pub fn reset(&mut self) -> Hold {
        self.parts.clear();
        self.on = false;
        self.hold()
    }

    fn covers(&self, at: (i32, i32)) -> bool {
        self.parts.iter().any(|part| part.contains(at.0, at.1))
    }

    /// What should hold now.
    #[must_use]
    pub fn hold(&self) -> Hold {
        if !self.shown || self.parts.is_empty() {
            return Hold::Through;
        }
        match self.frame {
            Some(frame) if self.on => Hold::Taking {
                surface: self.parts.clone(),
                around: outside(frame, &self.parts),
            },
            _ => Hold::Watching(self.parts.clone()),
        }
    }
}

/// `frame` without `parts`, as rectangles that do not overlap: the part of
/// the Island's window that is not its surface.
#[must_use]
pub fn outside(frame: Rect, parts: &[Rect]) -> Vec<Rect> {
    let mut left = vec![frame];
    for part in parts {
        left = left
            .into_iter()
            .flat_map(|rect| without(rect, part))
            .collect();
    }
    left
}

/// The surface's `parts` as spans across the screen: each run of parts
/// that touch or overlap from left to right, as (left, right). One span is
/// one capsule; two are a split, with the gap between them. For the log:
/// CI aims by it (scripts/ci/island-pointer.ps1).
#[must_use]
pub fn spans(parts: &[Rect]) -> Vec<(i32, i32)> {
    let mut edges: Vec<(i32, i32)> = parts.iter().map(|part| (part.left, part.right)).collect();
    edges.sort_unstable();
    let mut spans: Vec<(i32, i32)> = Vec::new();
    for (left, right) in edges {
        match spans.last_mut() {
            Some(last) if left <= last.1 => last.1 = last.1.max(right),
            _ => spans.push((left, right)),
        }
    }
    spans
}

/// Whether a mouse message was made by Windows from a finger or a pen,
/// from the message's extra information. Windows marks such messages: the
/// top 24 bits say "from touch or pen". Neither ever makes the Island's
/// window take the pointer: Windows gives a touch or a pen's tap to its
/// window before anything of ours could let go, so a tap is told as a tap.
#[must_use]
pub fn from_finger_or_pen(extra: isize) -> bool {
    // The mark is the same in a 32-bit and a 64-bit value: only the low
    // 32 bits carry it.
    const SIGNATURE: isize = 0xFF51_5700;
    const MASK: isize = 0xFFFF_FF00;
    extra & MASK == SIGNATURE
}

/// `rect` without `hole`: up to four rectangles (above, below, left of and
/// right of the hole).
fn without(rect: Rect, hole: &Rect) -> Vec<Rect> {
    let Some(cut) = rect.intersection(hole) else {
        return vec![rect];
    };
    let band = |left, top, right, bottom| Rect {
        left,
        top,
        right,
        bottom,
    };
    [
        band(rect.left, rect.top, rect.right, cut.top),
        band(rect.left, cut.bottom, rect.right, rect.bottom),
        band(rect.left, cut.top, cut.left, cut.bottom),
        band(cut.right, cut.top, rect.right, cut.bottom),
    ]
    .into_iter()
    .filter(|piece| piece.width() > 0 && piece.height() > 0)
    .collect()
}

/// One part of the Island's surface as the page gives it: physical pixels
/// from the top left of the Island's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The page's `parts` on screen, for a window whose top left is at
/// (`left`, `top`) and that is `width` x `height`: each part moved there
/// and cut to the window, and a part that is empty or wholly outside left
/// out. A page can never make the sensor watch beyond its own window.
#[must_use]
pub fn on_screen(parts: &[Part], left: i32, top: i32, width: i32, height: i32) -> Vec<Rect> {
    let window = Rect {
        left,
        top,
        right: left.saturating_add(width),
        bottom: top.saturating_add(height),
    };
    parts
        .iter()
        .filter_map(|part| {
            let rect = Rect {
                left: left.saturating_add(part.x),
                top: top.saturating_add(part.y),
                right: left.saturating_add(part.x).saturating_add(part.width),
                bottom: top.saturating_add(part.y).saturating_add(part.height),
            };
            rect.intersection(&window)
        })
        .collect()
}

/// A meeting link is at most this long: longer is not a link anyone sent.
const LINK_MAX: usize = 2048;

/// `link` if it is a link the Island's Join may open: an `https://` web
/// address with a host, in one piece. The link comes from the user's own
/// calendar, but it is handed to the shell, which would also run a file
/// or a program: only a web address ever gets there.
#[must_use]
pub fn meeting_link(link: &str) -> Option<&str> {
    let rest = link.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let plain = link.len() <= LINK_MAX
        && link.chars().all(|c| {
            c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '|')
        });
    let named = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
        && host
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric());
    (plain && named).then_some(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_https_address_is_opened() {
        for link in [
            "https://meet.example.com/abc-defg-hij",
            "https://teams.example.com/l/meetup-join/19%3ameeting?context=%7b%22Tid%22%7d",
            "https://example.zoom.us:443/j/123?pwd=a.b_c",
        ] {
            assert_eq!(meeting_link(link), Some(link));
        }
        for link in [
            "",
            "https://",
            "http://meet.example.com/abc",
            "HTTPS://meet.example.com/abc",
            "file:///C:/Windows/System32/calc.exe",
            "C:\\Windows\\System32\\calc.exe",
            "ms-settings:privacy",
            "https:///C:/calc.exe",
            "https://user@evil.example/abc",
            "https://meet.example.com/a b",
            "https://meet.example.com/\"& calc",
            "https://meet.example.com/a\nb",
            "https://-bad.example/x",
            " https://meet.example.com/abc",
        ] {
            assert_eq!(meeting_link(link), None, "{link:?}");
        }
        let long = format!("https://meet.example.com/{}", "a".repeat(LINK_MAX));
        assert_eq!(meeting_link(&long), None);
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn pill() -> Vec<Rect> {
        vec![rect(900, 16, 1100, 60)]
    }

    /// The window the tests' surfaces are drawn in.
    const FRAME: Rect = Rect {
        left: 760,
        top: 16,
        right: 1240,
        bottom: 176,
    };
    /// On the pill, and in the window beside it.
    const ON: (i32, i32) = (1000, 40);
    const BESIDE: (i32, i32) = (800, 100);
    const AWAY: (i32, i32) = (100, 900);

    /// A pointer whose window is placed and shown.
    fn shown() -> Pointer {
        let mut pointer = Pointer::default();
        pointer.placed(FRAME, Vec::new(), AWAY);
        pointer.shown(true);
        pointer
    }

    /// Taking the pointer on `surface` in the tests' window.
    fn taking(surface: &[Rect]) -> Hold {
        Hold::Taking {
            surface: surface.to_vec(),
            around: outside(FRAME, surface),
        }
    }

    fn area(rects: &[Rect]) -> i64 {
        rects
            .iter()
            .map(|rect| i64::from(rect.width()) * i64::from(rect.height()))
            .sum()
    }

    #[test]
    fn nothing_is_watched_until_the_window_shows_a_surface() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.hold(), Hold::Through);
        pointer.placed(FRAME, Vec::new(), AWAY);
        // The page has a surface, but the window is hidden.
        assert_eq!(pointer.hit(pill(), false, AWAY), Hold::Through);
        assert_eq!(pointer.shown(true), Hold::Watching(pill()));
        // Nothing live any more: no parts.
        assert_eq!(pointer.hit(Vec::new(), false, AWAY), Hold::Through);
    }

    #[test]
    fn the_sensor_hands_the_pointer_to_the_window_and_the_page_hands_it_back() {
        let mut pointer = shown();
        assert_eq!(pointer.hit(pill(), false, AWAY), Hold::Watching(pill()));
        let (hold, sensed) = pointer.sensed(ON);
        assert_eq!(sensed, Sensed::Came);
        assert_eq!(hold, taking(&pill()));
        // The page sees it and grows: still taking, guarding around the
        // larger parts.
        let hover = vec![rect(810, 16, 1190, 124)];
        assert_eq!(pointer.hit(hover.clone(), true, ON), taking(&hover));
        // The pointer left the surface: clicks pass again, the sensor
        // watches the surface as it is now.
        assert_eq!(
            pointer.hit(hover.clone(), false, AWAY),
            Hold::Watching(hover)
        );
    }

    #[test]
    fn the_window_gives_the_pointer_back_without_the_page() {
        let mut pointer = shown();
        pointer.hit(pill(), false, AWAY);
        assert_eq!(pointer.sensed(ON).1, Sensed::Came);
        // The page hangs. The pointer moves off the surface, onto the rest
        // of the window, which the sensor guards: let through at once.
        let (hold, sensed) = pointer.sensed(BESIDE);
        assert_eq!(sensed, Sensed::Left);
        assert_eq!(hold, Hold::Watching(pill()));
        // And it can come back.
        assert_eq!(pointer.sensed(ON).1, Sensed::Came);
    }

    #[test]
    fn the_pages_word_alone_never_takes_the_pointer() {
        let mut pointer = shown();
        // The page says the pointer is on the surface; it is not.
        assert_eq!(pointer.hit(pill(), true, BESIDE), Hold::Watching(pill()));
        assert_eq!(pointer.hit(pill(), true, AWAY), Hold::Watching(pill()));
        // A late word from the page, after the pointer left by the guard.
        pointer.sensed(ON);
        pointer.sensed(BESIDE);
        assert_eq!(pointer.hit(pill(), true, BESIDE), Hold::Watching(pill()));
        // The surface shrank from under a pointer that stayed put.
        pointer.sensed(ON);
        let small = vec![rect(900, 16, 950, 60)];
        assert_eq!(pointer.hit(small.clone(), true, ON), Hold::Watching(small));
    }

    #[test]
    fn a_pointer_the_page_never_saw_is_given_back() {
        let mut pointer = shown();
        pointer.hit(pill(), false, AWAY);
        assert_eq!(pointer.sensed(ON).1, Sensed::Came);
        // It left again before the page saw it: the page says so, with the
        // same parts, after its short wait.
        assert_eq!(pointer.hit(pill(), false, AWAY), Hold::Watching(pill()));
    }

    #[test]
    fn a_page_that_leaves_has_no_surface() {
        let mut pointer = shown();
        pointer.hit(pill(), false, AWAY);
        pointer.sensed(ON);
        // The page reloads under the pointer.
        assert_eq!(pointer.reset(), Hold::Through);
        assert_eq!(pointer.sensed(ON), (Hold::Through, Sensed::Nothing));
        // Loaded again, it says what it draws.
        assert_eq!(pointer.hit(pill(), false, ON), Hold::Watching(pill()));
    }

    #[test]
    fn hiding_the_window_lets_everything_through_and_forgets_the_pointer() {
        let mut pointer = shown();
        assert!(matches!(pointer.hit(pill(), true, ON), Hold::Taking { .. }));
        // A full-screen app came to the front.
        assert_eq!(pointer.shown(false), Hold::Through);
        // Back: the pointer is not assumed to be where it was.
        assert_eq!(pointer.shown(true), Hold::Watching(pill()));
    }

    #[test]
    fn a_stray_sensor_event_changes_nothing() {
        let mut pointer = Pointer::default();
        // Hidden, or with no surface, an event from the sensor is stale.
        assert_eq!(pointer.sensed(ON), (Hold::Through, Sensed::Nothing));
        pointer.placed(FRAME, Vec::new(), AWAY);
        pointer.shown(true);
        assert_eq!(pointer.sensed(ON), (Hold::Through, Sensed::Nothing));
        assert_eq!(pointer.hit(pill(), false, AWAY), Hold::Watching(pill()));
        // Watching, an event with the pointer elsewhere by now.
        assert_eq!(
            pointer.sensed(AWAY),
            (Hold::Watching(pill()), Sensed::Nothing)
        );
    }

    #[test]
    fn the_parts_follow_the_window() {
        let mut pointer = shown();
        pointer.hit(pill(), true, ON);
        let frame = FRAME.offset(300, 4);
        let moved = vec![rect(1200, 20, 1400, 64)];
        // The window moved from under the pointer.
        assert_eq!(
            pointer.placed(frame, moved.clone(), ON),
            Hold::Watching(moved)
        );
    }

    #[test]
    fn a_finger_and_a_pen_are_told_from_a_mouse() {
        // A mouse: no extra information, or an app's own.
        assert!(!from_finger_or_pen(0));
        assert!(!from_finger_or_pen(0x1234_5678));
        // A finger (bit 7 set) and a pen (bit 7 clear), any contact id.
        assert!(from_finger_or_pen(0xFF51_5780));
        assert!(from_finger_or_pen(0xFF51_57FF));
        assert!(from_finger_or_pen(0xFF51_5700));
        assert!(from_finger_or_pen(0xFF51_5701));
        // Close, but not the mark.
        assert!(!from_finger_or_pen(0xFF51_5800));
        assert!(!from_finger_or_pen(0x0051_5780));
    }

    #[test]
    fn a_split_surface_is_two_spans_with_the_gap_between() {
        assert!(spans(&[]).is_empty());
        // One capsule, cut into rows.
        let one = [
            rect(904, 16, 1096, 18),
            rect(900, 18, 1100, 58),
            rect(904, 58, 1096, 60),
        ];
        assert_eq!(spans(&one), vec![(900, 1100)]);
        // Two, six pixels apart, given in any order.
        let two = [
            rect(1006, 16, 1200, 60),
            rect(804, 18, 996, 58),
            rect(800, 20, 1000, 56),
            rect(1010, 18, 1196, 58),
        ];
        assert_eq!(spans(&two), vec![(800, 1000), (1006, 1200)]);
        // Parts that only touch are one span.
        assert_eq!(
            spans(&[rect(0, 0, 10, 4), rect(10, 0, 20, 4)]),
            vec![(0, 20)]
        );
    }

    #[test]
    fn the_guard_is_the_window_without_the_surface() {
        // A surface with rounded ends, as the page cuts it into rows.
        let surface = vec![
            rect(904, 16, 1096, 18),
            rect(901, 18, 1099, 20),
            rect(900, 20, 1100, 56),
            rect(901, 56, 1099, 58),
            rect(904, 58, 1096, 60),
        ];
        let guard = outside(FRAME, &surface);
        // Together they are the window, and nothing is covered twice.
        assert_eq!(area(&guard) + area(&surface), area(&[FRAME]));
        for (at, one) in guard.iter().enumerate() {
            assert!(surface.iter().all(|part| one.intersection(part).is_none()));
            assert!(
                guard[at + 1..]
                    .iter()
                    .all(|other| one.intersection(other).is_none())
            );
            assert_eq!(one.intersection(&FRAME), Some(*one));
        }
        // A corner the rounding leaves open belongs to the guard.
        assert!(guard.iter().any(|rect| rect.contains(900, 16)));
        assert!(!guard.iter().any(|rect| rect.contains(1000, 40)));
        // No surface: the whole window. A surface over all of it: nothing.
        assert_eq!(outside(FRAME, &[]), vec![FRAME]);
        assert!(outside(FRAME, &[FRAME]).is_empty());
    }

    #[test]
    fn parts_land_on_screen_and_never_leave_the_window() {
        let parts = [
            Part {
                x: 139,
                y: 0,
                width: 202,
                height: 44,
            },
            // Reaches past the window's right edge.
            Part {
                x: 400,
                y: 10,
                width: 200,
                height: 20,
            },
            // Wholly outside, and empty.
            Part {
                x: 600,
                y: 0,
                width: 10,
                height: 10,
            },
            Part {
                x: 10,
                y: 10,
                width: 0,
                height: 10,
            },
        ];
        assert_eq!(
            on_screen(&parts, 720, 16, 480, 160),
            vec![rect(859, 16, 1061, 60), rect(1120, 26, 1200, 46)]
        );
        // Values no window has don't overflow.
        let wild = [Part {
            x: i32::MAX,
            y: i32::MIN,
            width: i32::MAX,
            height: i32::MAX,
        }];
        assert!(on_screen(&wild, 720, 16, 480, 160).is_empty());
    }
}
