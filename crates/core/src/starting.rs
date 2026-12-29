//! What shows while a start by the user's own hand is slow: a small card
//! that says so, where the dock will be (owner, 2026-12-24).
//!
//! The first start on a PC can take ten seconds, nearly all of it Windows'
//! own web view starting for the first time, and until then nothing of
//! Kaleo is on screen. The installer waits that out (`--warm-up`), so this
//! is for the starts it couldn't. The card is plain pixels in a window of
//! its own (`win::starting`): no web view, no pointer, no keyboard. It goes
//! once the dock has drawn, and the Windows taskbar hides only then, as
//! ever.
//!
//! The start with Windows never shows it: Windows runs that one with
//! [`AT_SIGN_IN_ARG`].

use std::time::Duration;

use crate::appbar::{Edge, Rect, to_px};
use crate::shadow::{RoundRect, ShadowBitmap, ShadowSpec, render};

/// Windows' own start at sign-in is told apart by this (`win::autostart`).
pub const AT_SIGN_IN_ARG: &str = "--at-sign-in";

/// The start of a new version by the update's guard (`update::guard`).
pub const AFTER_UPDATE_ARG: &str = "--after-update";

/// How long a start may take before the card shows, from the click.
pub const AFTER: Duration = Duration::from_secs(2);

/// Corners of the card, as our toasts have them (`.note-toast`), in DIP.
const RADIUS: f64 = 20.0;
/// Around the words, and from the screen's edge.
const PAD_X: f64 = 18.0;
const PAD_Y: f64 = 14.0;
const FROM_EDGE: f64 = 16.0;
/// Between two lines, where the words need two.
const LEADING: f64 = 4.0;
/// The words' size (`--kd-type-text-body-size`).
pub const TEXT_SIZE: f64 = 13.0;

/// Whether the user started this copy: from the Start menu, with a double
/// click or on the installer's last page. Windows' start at sign-in isn't,
/// nor is a copy the license or an update started.
#[must_use]
pub fn by_hand<S: AsRef<str>>(args: impl IntoIterator<Item = S>) -> bool {
    const NOT_BY_HAND: [&str; 3] = [AT_SIGN_IN_ARG, AFTER_UPDATE_ARG, crate::license::AFTER_ARG];
    !args
        .into_iter()
        .any(|arg| NOT_BY_HAND.contains(&arg.as_ref()))
}

/// Whether Windows started this copy at sign-in.
#[must_use]
pub fn at_sign_in<S: AsRef<str>>(args: impl IntoIterator<Item = S>) -> bool {
    args.into_iter().any(|arg| arg.as_ref() == AT_SIGN_IN_ARG)
}

/// When the card is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Due(Option<Duration>);

impl Due {
    /// For a start; ages are those of the process.
    #[must_use]
    pub fn new(by_hand: bool) -> Self {
        Self(by_hand.then_some(AFTER))
    }

    /// The user clicked Kaleo Dock again while it starts.
    pub fn clicked(&mut self, age: Duration) {
        let then = age + AFTER;
        self.0 = Some(self.0.map_or(then, |due| due.min(then)));
    }

    /// How long until it is due; `None` if it isn't.
    #[must_use]
    pub fn within(self, age: Duration) -> Option<Duration> {
        self.0.map(|due| due.saturating_sub(age))
    }
}

/// What the card says. Only the first start is worth an explanation.
#[must_use]
pub fn words(first: bool) -> &'static [&'static str] {
    const ALL: [&str; 2] = [
        "Starting Kaleo Dock.",
        "The first start takes a few seconds.",
    ];
    if first { &ALL } else { &ALL[..1] }
}

/// The card's lines: one, or a line for each sentence where the screen is
/// too narrow for that. `width` measures words in pixels.
#[must_use]
pub fn lines(
    sentences: &[&str],
    width: impl Fn(&str) -> i32,
    room: i32,
    scale: f64,
) -> Vec<String> {
    let one = sentences.join(" ");
    if width(&one) + 2 * to_px(PAD_X + FROM_EDGE, scale) <= room {
        return vec![one];
    }
    sentences.iter().map(|&line| line.to_owned()).collect()
}

/// The card's sizes in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub width: i32,
    pub height: i32,
    /// Where the words begin, and from one line to the next.
    pub text: (i32, i32),
    pub line: i32,
}

impl Card {
    /// Around `count` lines, the widest `widest` px wide, each `high` px.
    #[must_use]
    pub fn around(widest: i32, high: i32, count: usize, scale: f64) -> Self {
        let (x, y) = (to_px(PAD_X, scale), to_px(PAD_Y, scale));
        let line = high + to_px(LEADING, scale);
        let more = i32::try_from(count.saturating_sub(1)).unwrap_or(0);
        Self {
            width: widest + 2 * x,
            height: high + more * line + 2 * y,
            text: (x, y),
            line,
        }
    }

    /// Where it goes: at the middle of the dock's edge of the screen, clear
    /// of the Windows taskbar (`work` leaves that out).
    #[must_use]
    pub fn place(&self, edge: Edge, work: Rect, scale: f64) -> Rect {
        let gap = to_px(FROM_EDGE, scale);
        let mid_x = work.left + (work.width() - self.width) / 2;
        let mid_y = work.top + (work.height() - self.height) / 2;
        let (left, top) = match edge {
            Edge::Bottom => (mid_x, work.bottom - gap - self.height),
            Edge::Top => (mid_x, work.top + gap),
            Edge::Left => (work.left + gap, mid_y),
            Edge::Right => (work.right - gap - self.width, mid_y),
        };
        Rect {
            left,
            top,
            right: left + self.width,
            bottom: top + self.height,
        }
    }
}

/// The card's colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub paper: [u8; 3],
    pub ink: [u8; 3],
    /// The hairline at its edge, RGBA.
    pub line: [u8; 4],
    pub shadow: bool,
    pub dark: bool,
}

impl Look {
    /// `--kd-page-raised`, `--kd-ink-primary` and `--kd-page-line`.
    pub const LIGHT: Self = Self {
        paper: [0xf8, 0xf6, 0xf1],
        ink: [0x16, 0x18, 0x1b],
        line: [0x16, 0x18, 0x1b, 0x1a],
        shadow: true,
        dark: false,
    };
    pub const DARK: Self = Self {
        paper: [0x18, 0x1a, 0x1f],
        ink: [0xf4, 0xf1, 0xea],
        line: [0xf4, 0xf1, 0xea, 0x1f],
        shadow: true,
        dark: true,
    };

    /// A high contrast theme's own colours: no shadow, a line that shows.
    #[must_use]
    pub const fn contrast(paper: [u8; 3], ink: [u8; 3]) -> Self {
        let [r, g, b] = ink;
        Self {
            paper,
            ink,
            line: [r, g, b, 255],
            shadow: false,
            dark: false,
        }
    }
}

/// The card with its shadow, as `UpdateLayeredWindow` wants it. `words` is
/// how much of each of the card's pixels the words cover, row by row.
#[must_use]
pub fn paint(card: &Card, words: &[u8], look: &Look, scale: f64) -> ShadowBitmap {
    let mut spec = ShadowSpec::glass(card.width, card.height, RADIUS, scale, look.dark);
    if !look.shadow {
        spec.color = [0; 4];
    }
    let mut bitmap = render(&spec);
    let shape = |inset: f64| RoundRect {
        x: inset,
        y: inset,
        w: f64::from(card.width) - 2.0 * inset,
        h: f64::from(card.height) - 2.0 * inset,
        r: (spec.radius - inset).min(f64::from(card.height) / 2.0 - inset),
    };
    let (outer, inner) = (shape(0.0), shape(scale.round().max(1.0)));
    let (wide, high) = (size(card.width), size(card.height));
    let (left, top) = (size(bitmap.glass_x), size(bitmap.glass_y));
    let stride = size(bitmap.width);
    let line = f32::from(look.line[3]) / 255.0;
    for y in 0..high {
        for x in 0..wide {
            let cover = outer.coverage(x, y);
            let hair = line * (1.0 - inner.coverage(x, y));
            let word = f32::from(words.get(y * wide + x).copied().unwrap_or(0)) / 255.0;
            let at = ((y + top) * stride + x + left) * 4;
            let Some(pixel) = bitmap.pixels.get_mut(at..at + 4) else {
                continue;
            };
            // Blue, green, red, alpha, premultiplied, over the shadow that
            // is left at the rounded corners.
            for (to, from) in [2, 1, 0].into_iter().enumerate() {
                let paper = mix(
                    f32::from(look.paper[from]),
                    f32::from(look.line[from]),
                    hair,
                );
                let colour = mix(paper, f32::from(look.ink[from]), word);
                pixel[to] = add(pixel[to], colour * cover);
            }
            pixel[3] = add(pixel[3], 255.0 * cover);
        }
    }
    bitmap
}

fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

fn add(under: u8, over: f32) -> u8 {
    // Clamped first, so the cast can't truncate.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let sum = (f32::from(under) + over).round().clamp(0.0, 255.0) as u8;
    sum
}

fn size(px: i32) -> usize {
    usize::try_from(px).unwrap_or(0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };

    #[test]
    fn only_a_start_by_hand_shows_it_and_only_after_two_seconds() {
        let at = |ms| Duration::from_millis(ms);
        assert!(by_hand(["kaleo-dock.exe"]));
        assert!(!by_hand(["kaleo-dock.exe", AT_SIGN_IN_ARG]));
        assert!(!by_hand(["kaleo-dock.exe", AFTER_UPDATE_ARG]));
        assert!(!by_hand([
            "kaleo-dock.exe",
            crate::license::AFTER_ARG,
            "1-2"
        ]));

        let hand = Due::new(true);
        assert_eq!(hand.within(at(300)), Some(at(1700)));
        assert_eq!(hand.within(at(2500)), Some(Duration::ZERO));
        // With Windows: never, unless the user clicks it meanwhile.
        let mut sign_in = Due::new(false);
        assert_eq!(sign_in.within(at(60_000)), None);
        sign_in.clicked(at(5000));
        assert_eq!(sign_in.within(at(5000)), Some(AFTER));
        // A click again doesn't put it off.
        sign_in.clicked(at(6000));
        assert_eq!(sign_in.within(at(6000)), Some(at(1000)));
        let mut hand = hand;
        hand.clicked(at(1000));
        assert_eq!(hand.within(at(1000)), Some(at(1000)));
    }

    #[test]
    fn the_first_start_says_why_and_a_narrow_screen_takes_two_lines() {
        let wide = |text: &str| i32::try_from(text.len()).unwrap() * 7;
        assert_eq!(
            lines(words(true), wide, 1920, 1.0),
            ["Starting Kaleo Dock. The first start takes a few seconds."]
        );
        assert_eq!(
            lines(words(true), wide, 400, 1.0),
            [
                "Starting Kaleo Dock.",
                "The first start takes a few seconds."
            ]
        );
        assert_eq!(
            lines(words(false), wide, 1920, 1.0),
            ["Starting Kaleo Dock."]
        );
    }

    #[test]
    fn it_stands_at_the_dock_s_edge_inside_the_screen_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
            let card = Card::around(to_px(360.0, scale), to_px(18.0, scale), 1, scale);
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                let at = card.place(edge, SCREEN, scale);
                assert_eq!((at.width(), at.height()), (card.width, card.height));
                assert!(
                    at.left >= SCREEN.left && at.right <= SCREEN.right,
                    "{scale} {edge:?}"
                );
                assert!(
                    at.top >= SCREEN.top && at.bottom <= SCREEN.bottom,
                    "{scale} {edge:?}"
                );
                let gap = to_px(FROM_EDGE, scale);
                let to_edge = match edge {
                    Edge::Bottom => SCREEN.bottom - at.bottom,
                    Edge::Top => at.top - SCREEN.top,
                    Edge::Left => at.left - SCREEN.left,
                    Edge::Right => SCREEN.right - at.right,
                };
                assert_eq!(to_edge, gap, "{scale} {edge:?}");
            }
            let two = Card::around(card.width, to_px(18.0, scale), 2, scale);
            assert_eq!(two.height, card.height + two.line);
        }
    }

    #[test]
    fn its_colours_are_the_app_s_and_read_well() {
        let css = include_str!("../../../src/styles/tokens.css");
        let hex = |c: &[u8]| {
            c.iter()
                .fold("#".to_owned(), |all, one| format!("{all}{one:02x}"))
        };
        for look in [Look::LIGHT, Look::DARK] {
            for (name, colour) in [
                ("page-raised", &look.paper[..]),
                ("ink-primary", &look.ink[..]),
                ("page-line", &look.line[..]),
            ] {
                let is = format!("--kd-{name}: {};", hex(colour));
                assert!(css.contains(&is), "{is}");
            }
            assert_ne!(look.paper, [255; 3]);
            let light = |[r, g, b]: [u8; 3]| {
                let one = |c: u8| (f64::from(c) / 255.0).powf(2.2);
                0.2126 * one(r) + 0.7152 * one(g) + 0.0722 * one(b) + 0.05
            };
            let (paper, ink) = (light(look.paper), light(look.ink));
            assert!(paper.max(ink) / paper.min(ink) > 10.0);
        }
    }

    #[test]
    fn the_card_is_solid_with_round_corners_and_the_words_in_ink() {
        let card = Card::around(100, 18, 1, 1.0);
        let mut mask = vec![0; size(card.width * card.height)];
        let middle = size(card.height / 2) * size(card.width) + size(card.width / 2);
        mask[middle] = 255;
        for look in [
            Look::LIGHT,
            Look::DARK,
            Look::contrast([0; 3], [255, 255, 0]),
        ] {
            let drawn = paint(&card, &mask, &look, 1.0);
            let pixel = |x: i32, y: i32| {
                let at = size((y + drawn.glass_y) * drawn.width + x + drawn.glass_x) * 4;
                <[u8; 4]>::try_from(&drawn.pixels[at..at + 4]).unwrap()
            };
            let bgra = |[r, g, b]: [u8; 3]| [b, g, r, 255];
            assert_eq!(pixel(card.width / 2, card.height / 2), bgra(look.ink));
            assert_eq!(pixel(card.width / 2 + 3, card.height / 2), bgra(look.paper));
            assert!(
                pixel(0, 0)[3] < 80,
                "the corner is round: {:?}",
                pixel(0, 0)
            );
            // Premultiplied: no colour is above its alpha.
            assert!(
                drawn
                    .pixels
                    .chunks_exact(4)
                    .all(|p| p[..3].iter().all(|&c| c <= p[3]))
            );
        }
    }
}
