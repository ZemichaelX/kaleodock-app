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
//! page sees it; the page then says, with each change, which parts the
//! surface covers and whether the pointer is still on them. When it has
//! left, the window lets the pointer through again and the sensor watches.
//!
//! This file is the rule, with no Windows in it, so it is tested on any
//! OS. `src-tauri/src/island.rs` applies what it decides.

use crate::appbar::Rect;

/// Watches parts of the screen for the pointer while the Island's window
/// lets it through. The app gives the Island one (a window of its own
/// kind that draws nothing).
pub trait Sensor {
    /// Watch `parts` (screen pixels), in place of any watched before. The
    /// sensor says when the pointer comes onto them, once.
    fn arm(&mut self, parts: &[Rect]);
    /// Stop watching.
    fn disarm(&mut self);
}

/// What the Island's window and its sensor should be doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hold {
    /// Nothing to press: the window lets the pointer through and nothing
    /// is watched.
    Through,
    /// The window lets the pointer through and the sensor watches these
    /// parts (screen pixels).
    Watching(Vec<Rect>),
    /// The pointer is on the surface: the window takes it.
    Taking,
}

/// Who has the Island's pointer, from what the page and the sensor say.
#[derive(Debug, Default)]
pub struct Pointer {
    /// The surface's parts, in screen pixels. Empty: nothing shows.
    parts: Vec<Rect>,
    /// The page sees the pointer on the surface, or the sensor has just
    /// seen it come and the page has not said otherwise yet.
    on: bool,
    /// The window is on screen.
    shown: bool,
}

impl Pointer {
    /// The page's word: the surface covers `parts` (screen pixels) and the
    /// pointer is on it (`inside`) or not.
    pub fn hit(&mut self, parts: Vec<Rect>, inside: bool) -> Hold {
        self.parts = parts;
        self.on = inside;
        self.hold()
    }

    /// The sensor saw the pointer come onto the parts. The window takes
    /// it, and the page says where it is from here on.
    pub fn entered(&mut self) -> Hold {
        if self.shown && !self.parts.is_empty() {
            self.on = true;
        }
        self.hold()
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

    /// The parts moved with the window (a new work area or scale): the
    /// same parts at their new place.
    pub fn moved(&mut self, parts: Vec<Rect>) -> Hold {
        self.parts = parts;
        self.hold()
    }

    /// What should hold now.
    #[must_use]
    pub fn hold(&self) -> Hold {
        if !self.shown || self.parts.is_empty() {
            Hold::Through
        } else if self.on {
            Hold::Taking
        } else {
            Hold::Watching(self.parts.clone())
        }
    }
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

    #[test]
    fn nothing_is_watched_until_the_window_shows_a_surface() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.hold(), Hold::Through);
        // The page has a surface, but the window is hidden.
        assert_eq!(pointer.hit(pill(), false), Hold::Through);
        assert_eq!(pointer.shown(true), Hold::Watching(pill()));
        // Nothing live any more: no parts.
        assert_eq!(pointer.hit(Vec::new(), false), Hold::Through);
    }

    #[test]
    fn the_sensor_hands_the_pointer_to_the_window_and_the_page_hands_it_back() {
        let mut pointer = Pointer::default();
        pointer.shown(true);
        assert_eq!(pointer.hit(pill(), false), Hold::Watching(pill()));
        assert_eq!(pointer.entered(), Hold::Taking);
        // The page sees it and grows: still taking, on the larger parts.
        let hover = vec![rect(810, 16, 1190, 124)];
        assert_eq!(pointer.hit(hover.clone(), true), Hold::Taking);
        // The pointer left the surface: clicks pass again, the sensor
        // watches the surface as it is now.
        assert_eq!(pointer.hit(hover.clone(), false), Hold::Watching(hover));
    }

    #[test]
    fn a_pointer_the_page_never_saw_is_given_back() {
        let mut pointer = Pointer::default();
        pointer.shown(true);
        pointer.hit(pill(), false);
        assert_eq!(pointer.entered(), Hold::Taking);
        // It left again before the page saw it: the page says so, with the
        // same parts, after its short wait.
        assert_eq!(pointer.hit(pill(), false), Hold::Watching(pill()));
    }

    #[test]
    fn hiding_the_window_lets_everything_through_and_forgets_the_pointer() {
        let mut pointer = Pointer::default();
        pointer.shown(true);
        pointer.hit(pill(), true);
        assert_eq!(pointer.hold(), Hold::Taking);
        // A full-screen app came to the front.
        assert_eq!(pointer.shown(false), Hold::Through);
        // Back: the pointer is not assumed to be where it was.
        assert_eq!(pointer.shown(true), Hold::Watching(pill()));
    }

    #[test]
    fn a_stray_sensor_event_changes_nothing() {
        let mut pointer = Pointer::default();
        // Hidden, or with no surface, an event from the sensor is stale.
        assert_eq!(pointer.entered(), Hold::Through);
        pointer.shown(true);
        assert_eq!(pointer.entered(), Hold::Through);
        assert_eq!(pointer.hit(pill(), false), Hold::Watching(pill()));
    }

    #[test]
    fn the_parts_follow_the_window() {
        let mut pointer = Pointer::default();
        pointer.shown(true);
        pointer.hit(pill(), false);
        let moved = vec![rect(1200, 20, 1450, 75)];
        assert_eq!(pointer.moved(moved.clone()), Hold::Watching(moved));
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
