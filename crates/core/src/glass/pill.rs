//! Whether a window that lies under the Island is clear there (KD-496).
//!
//! A gadget, a recorder's frame or a helper lies over the desktop and draws
//! nothing where the Island stands. Windows doesn't say so, but the screen
//! does: what it shows there is the wallpaper. So the place the Island opens
//! to is held against it, as the dock's is ([`super::beside`]), in bands from
//! the top down: an app's window is told by the first.
//!
//! - Beside the closed Island the screen shows it as it is, darker where the
//!   Island's shadow falls.
//! - Behind it, it is read through the glass, in the margin over its texts.
//!   Where they have a soft patch of their own that reaches into the margin;
//!   then what is beside it has to do, and the patch helps them over what a
//!   gadget would draw right there and nowhere else.
//! - The desktop's icons are left out. Without Windows' word for where they
//!   are, or without the wallpaper, a window is a window. So is one over a
//!   widget of Kaleo's own, and any that comes under the Island while next to
//!   nothing shows through its glass.
//!
//! Pixels in, an answer out; Windows is `kaleo_core::win::screen`'s.

use super::beside::{CELL, MARGIN, RIM, Shot, behind};
use super::made::Made;
use super::readable::{Desk, Same, TextLook, mixed};
use super::{Rect, whole};
use crate::appbar::{Edge, to_px};

/// How high a band is that is judged by itself, in DIP: a few words in one
/// are not lost in the rest.
const BAND: f64 = 48.0;
/// This far from the Island nothing is its own but its shadow, in DIP.
const EDGE: f64 = 4.0;
/// How far its shadow falls, to the sides, up and down, in DIP, and how much
/// darker it makes what lies there at most (`--kd-shadow-clear`,
/// `--kd-shadow-drop`, Dark).
const SHADOW: (f64, f64, f64) = (32.0, 20.0, 44.0);
const DIM: f64 = 0.28;

/// The closed Island as it stands on the screen.
#[derive(Clone, Debug)]
pub struct Pill<'a> {
    /// Its surfaces: one, or two side by side.
    pub parts: &'a [Rect],
    pub look: TextLook,
    /// Whether its texts have a soft patch behind them.
    pub patched: bool,
}

impl Desk {
    /// Whether `shot` shows only the wallpaper and the desktop's `icons` at
    /// the Island's place. `pill`: it stands there; `None` before it shows,
    /// and where what lies behind it is known.
    #[must_use]
    pub fn only_wallpaper(
        &self,
        shot: Shot<'_>,
        hidden: &[Rect],
        pill: Option<&Pill<'_>>,
        icons: Option<&[Rect]>,
        scale: f64,
    ) -> bool {
        let (Some(_), Some(icons)) = (&self.ground, icons) else {
            return false;
        };
        let bands = steps(shot.area.top, shot.area.bottom, to_px(BAND, scale));
        let mut any = false;
        for (top, bottom) in bands {
            let band = Rect {
                top,
                bottom,
                ..shot.area
            };
            match self.beside(shot, band, hidden, icons, scale) {
                Some(false) => return false,
                Some(true) => any = true,
                None => {}
            }
        }
        any && pill.is_none_or(|pill| self.through(shot, pill, icons, scale))
    }

    /// `None` where the Island and icons are all there is.
    fn beside(
        &self,
        shot: Shot<'_>,
        band: Rect,
        hidden: &[Rect],
        icons: &[Rect],
        scale: f64,
    ) -> Option<bool> {
        let px = |dip| to_px(dip, scale);
        let grown = |by: (f64, f64, f64)| {
            hidden.iter().map(move |part| Rect {
                left: part.left - px(by.0),
                top: part.top - px(by.1),
                right: part.right + px(by.0),
                bottom: part.bottom + px(by.2),
            })
        };
        let own: Vec<Rect> = grown((EDGE, EDGE, EDGE)).collect();
        let shade: Vec<Rect> = grown(SHADOW).collect();
        let on = |places: &[Rect], cell: &Rect| {
            places
                .iter()
                .any(|place| place.intersection(cell).is_some())
        };
        let plain = |_: i32, colour| Some(colour);
        let mut same = Same::default();
        for (top, bottom) in steps(band.top, band.bottom, px(CELL)) {
            for (left, right) in steps(band.left, band.right, px(CELL)) {
                let cell = Rect {
                    left,
                    top,
                    right,
                    bottom,
                };
                if !on(&own, &cell) {
                    let dim = if on(&shade, &cell) { DIM } else { 0.0 };
                    self.hold(&mut same, shot, cell, icons, dim, &plain);
                }
            }
        }
        (!same.is_empty()).then(|| same.is_it())
    }

    /// Whether the wallpaper is behind the glass of `pill`.
    fn through(&self, shot: Shot<'_>, pill: &Pill<'_>, icons: &[Rect], scale: f64) -> bool {
        if pill.patched {
            return true;
        }
        let Some(made) = self.dock_made(pill.look, true) else {
            return false;
        };
        let mut any = false;
        for part in pill.parts {
            let ends = part.height() / 2;
            let from = to_px(RIM, scale);
            let to = whole(f64::from(part.height()) * MARGIN).max(from + 2);
            let seen = |y: i32, colour| behind(colour, glass_at(&made, y - part.top, scale));
            let mut same = Same::default();
            for (left, right) in steps(part.left + ends, part.right - ends, to_px(CELL, scale)) {
                let cell = Rect {
                    left,
                    top: part.top + from,
                    right,
                    bottom: part.top + to,
                };
                self.hold(&mut same, shot, cell, icons, 0.0, &seen);
            }
            // A round one has no margin, and icons may be all there is.
            if !same.is_empty() {
                any = true;
                if !same.is_near() {
                    return false;
                }
            }
        }
        any || pill.parts.iter().any(|part| on_icons(part, icons))
    }

    /// Holds one `cell` of `shot` against the wallpaper, its colours by `seen`
    /// for each row.
    fn hold(
        &self,
        same: &mut Same,
        shot: Shot<'_>,
        cell: Rect,
        icons: &[Rect],
        dim: f64,
        seen: &dyn Fn(i32, [u8; 3]) -> Option<[u8; 3]>,
    ) {
        let colours: Option<Vec<_>> = (cell.top..cell.bottom)
            .flat_map(|y| (cell.left..cell.right).map(move |x| (x, y)))
            .map(|(x, y)| seen(y, shot.at(x, y)?))
            .collect();
        if let Some((wallpaper, seen)) =
            self.ground.as_ref().zip(colours.as_deref().and_then(mixed))
        {
            same.look(wallpaper, icons, cell, seen, dim);
        }
    }
}

fn on_icons(part: &Rect, icons: &[Rect]) -> bool {
    icons.iter().any(|icon| icon.intersection(part).is_some())
}

/// The glass `deep` pixels under the Island's upper edge: its light and shade
/// fall as on a dock along the screen's lower edge.
fn glass_at(made: &Made, deep: i32, scale: f64) -> [f64; 4] {
    made.at(Edge::Bottom, (f64::from(deep) + 0.5) / scale)
}

/// `from` to `to` in pieces of `side`; the last may be smaller.
fn steps(from: i32, to: i32, side: i32) -> impl Iterator<Item = (i32, i32)> {
    let side = side.max(1);
    (from..to)
        .step_by(usize::try_from(side).unwrap_or(1))
        .map(move |at| (at, (at + side).min(to)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass::{GlassSettings, GlassStyle, Ground, Small, ToneChoice};
    use crate::island::look::opens_to;
    use crate::tone::{Fit, Placement, Tone};

    type Paper<'a> = &'a dyn Fn(i32, i32) -> [u8; 3];
    /// Its name, the tone the Island has on it, and its colours.
    type Named = (&'static str, Tone, Box<dyn Fn(i32, i32) -> [u8; 3]>);

    const MONITOR: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    /// An icon whose name lies half behind the closed Island.
    const ICON: Rect = Rect {
        left: 1000,
        top: 10,
        right: 1100,
        bottom: 110,
    };

    fn desk(paper: Paper<'_>, tone: Tone, style: GlassStyle) -> Desk {
        let read = |side: i32| -> Vec<u8> {
            (0..1080 / side)
                .flat_map(|y| (0..1920 / side).map(move |x| (x * side, y * side)))
                .flat_map(|(x, y)| {
                    let [red, green, blue] = paper(x, y);
                    [blue, green, red, 255]
                })
                .collect()
        };
        let (small, fine) = (read(8), read(1));
        let picture = |bgra, width, height| Small {
            bgra,
            width,
            height,
        };
        let placement = Placement {
            width: 1920,
            height: 1080,
            fit: Fit::Fill,
            monitor: MONITOR,
            desktop: MONITOR,
        };
        Desk {
            glass: GlassSettings {
                style,
                tone: ToneChoice::Auto,
            },
            tone,
            solid: false,
            ground: Some(Ground::new(
                Some(picture(&small, 240, 135)),
                Some(picture(&fine, 1920, 1080)),
                &placement,
                [0; 3],
                1.0,
            )),
            scene: "game",
        }
    }

    fn look(tone: Tone, guard: Option<u8>) -> TextLook {
        TextLook {
            tone,
            guard,
            help: 0,
        }
    }

    /// The screen at the Island's place with `window` behind it: its glass in
    /// `look`, letters in it, its shadow, the icon's name.
    fn screen(
        desk: &Desk,
        parts: &[Rect],
        look: TextLook,
        scale: f64,
        window: Paper<'_>,
    ) -> (Vec<u8>, Rect) {
        let place = place(parts, scale);
        let Some(made) = desk.dock_made(look, true) else {
            return (Vec::new(), place);
        };
        let mut bgra = Vec::new();
        for y in place.top..place.bottom {
            for x in place.left..place.right {
                let letter = ICON.contains(x, y) && y > 70 && x % 5 < 2;
                let back = if letter { [250; 3] } else { window(x, y) };
                let colour = match parts.iter().find(|part| part.contains(x, y)) {
                    Some(part) if y - part.top > 8 && y - part.top < 36 && x % 6 < 2 => [20; 3],
                    Some(part) => {
                        let [red, green, blue, alpha] = glass_at(&made, y - part.top, scale);
                        let mut at = 0;
                        back.map(|back| {
                            let glass = [red, green, blue][at] * 255.0;
                            at += 1;
                            let mix = glass * alpha + f64::from(back) * (1.0 - alpha);
                            u8::try_from(whole(mix)).unwrap_or(u8::MAX)
                        })
                    }
                    None => {
                        let near = parts.iter().any(|part| {
                            (part.left - 12..part.right + 12).contains(&x) && y < part.bottom + 24
                        });
                        let by = if near && look.tone == Tone::Dark {
                            0.86
                        } else {
                            1.0
                        };
                        back.map(|back| {
                            u8::try_from(whole(f64::from(back) * by)).unwrap_or(u8::MAX)
                        })
                    }
                };
                bgra.extend([colour[2], colour[1], colour[0], 255]);
            }
        }
        (bgra, place)
    }

    fn place(parts: &[Rect], scale: f64) -> Rect {
        let closed = Rect {
            right: parts.last().map_or(0, |part| part.right),
            ..parts[0]
        };
        opens_to(closed, scale)
    }

    fn pill(scale: f64) -> Vec<Rect> {
        vec![Rect {
            left: 960 - to_px(100.0, scale),
            top: to_px(16.0, scale),
            right: 960 + to_px(100.0, scale),
            bottom: to_px(60.0, scale),
        }]
    }

    fn split() -> Vec<Rect> {
        let one = pill(1.0)[0];
        vec![
            one,
            Rect {
                left: one.right + 8,
                right: one.right + 52,
                ..one
            },
        ]
    }

    fn papers() -> [Named; 4] {
        [
            ("pale", Tone::Light, Box::new(|_, _| [226, 222, 214])),
            ("dark red", Tone::Dark, Box::new(|_, _| [40, 10, 14])),
            (
                "soft",
                Tone::Light,
                Box::new(|x, y| {
                    let part = |at: i32, of: i32| u8::try_from(at * 90 / of).unwrap_or(0);
                    [130 + part(x, 1920), 150 + part(y, 1080), 190]
                }),
            ),
            (
                "a city's windows",
                Tone::Dark,
                Box::new(|x, y| {
                    if x % 14 < 8 && y % 18 < 11 {
                        [238, 236, 230]
                    } else {
                        [18, 22, 30]
                    }
                }),
            ),
        ]
    }

    /// Whether the Island takes the desktop for bare, with `window` there.
    fn bare(
        desk: &Desk,
        parts: &[Rect],
        look: TextLook,
        scale: f64,
        window: Paper<'_>,
        patched: bool,
    ) -> bool {
        let (bgra, area) = screen(desk, parts, look, scale, window);
        let shot = Shot { bgra: &bgra, area };
        let pill = Pill {
            parts,
            look,
            patched,
        };
        desk.only_wallpaper(shot, parts, Some(&pill), Some(&[ICON]), scale)
    }

    #[test]
    fn a_gadget_that_is_clear_under_the_island_is_no_window() {
        for (name, tone, paper) in papers() {
            for (style, guards) in [
                (GlassStyle::Clear, &[None, Some(30)][..]),
                (GlassStyle::Prism, &[None]),
            ] {
                let desk = desk(&paper, tone, style);
                for guard in guards {
                    let look = look(tone, *guard);
                    let both = [(1.0, split()), (1.5, pill(1.5))];
                    let all = [(1.0, pill(1.0)), (1.25, pill(1.25))];
                    for (scale, parts) in both
                        .into_iter()
                        .chain(guard.is_none().then_some(all).into_iter().flatten())
                    {
                        let case = format!("{name} {style:?} {guard:?} {scale} {}", parts.len());
                        let is_bare =
                            |window: Paper<'_>| bare(&desk, &parts, look, scale, window, false);
                        assert!(is_bare(&paper), "{case}: a clear gadget");
                        assert!(!is_bare(&|_, _| [246; 3]), "{case}: a light window");
                        assert!(!is_bare(&|_, _| [30, 30, 34]), "{case}: a dark window");
                        assert!(!is_bare(&|_, _| [128; 3]), "{case}: a grey window");
                        // The gadget's one bar, where the Island opens to.
                        let bar = |x: i32, y: i32| {
                            if (300..330).contains(&y) {
                                [32, 34, 40]
                            } else {
                                paper(x, y)
                            }
                        };
                        assert!(!is_bare(&bar) || tone == Tone::Dark, "{case}: a bar");
                    }
                }
            }
        }
    }

    /// One that draws right behind the closed Island and nowhere else. Not on
    /// a wallpaper as busy as words: there it can't be told, and the Island
    /// has the glass for that one already.
    #[test]
    fn what_a_gadget_draws_behind_the_closed_island_is_seen() {
        let parts = pill(1.0);
        for (name, tone, paper) in &papers()[..3] {
            let (tone, desk) = (*tone, desk(paper, *tone, GlassStyle::Clear));
            let look = look(tone, None);
            for colour in [[250; 3], [16; 3], [200, 60, 60]] {
                // On a wallpaper of its own colour nobody sees it.
                if (0..3).all(|at| paper(960, 30)[at].abs_diff(colour[at]) < 40) {
                    continue;
                }
                let plate = |x: i32, y: i32| {
                    if parts[0].contains(x, y) {
                        colour
                    } else {
                        paper(x, y)
                    }
                };
                let case = format!("{name} {colour:?}");
                assert!(!bare(&desk, &parts, look, 1.0, &plate, false), "{case}");
                // With a patch behind its texts it can't be told.
                assert!(bare(&desk, &parts, look, 1.0, &plate, true), "{case}");
            }
        }
    }

    /// A line of words in the place it opens to, before it shows and while.
    #[test]
    fn words_in_the_place_it_opens_to_are_seen() {
        let parts = pill(1.0);
        for (name, tone, paper) in &papers()[..3] {
            let desk = desk(paper, *tone, GlassStyle::Clear);
            let words = |x: i32, y: i32| {
                if (240..254).contains(&y) && (800..960).contains(&x) && x % 8 < 4 {
                    [230, 30, 160]
                } else {
                    paper(x, y)
                }
            };
            assert!(
                !bare(&desk, &parts, look(*tone, None), 1.0, &words, false),
                "{name}"
            );
        }
    }

    #[test]
    fn nothing_is_taken_for_bare_that_cannot_be_told() {
        let (_, tone, paper) = &papers()[0];
        let known = desk(paper, *tone, GlassStyle::Clear);
        let parts = pill(1.0);
        let look = look(*tone, None);
        let (bgra, area) = screen(&known, &parts, look, 1.0, paper);
        let shot = Shot { bgra: &bgra, area };
        let pill = Pill {
            parts: &parts,
            look,
            patched: false,
        };
        let ask = |desk: &Desk, icons| desk.only_wallpaper(shot, &parts, Some(&pill), icons, 1.0);
        assert!(ask(&known, Some(&[ICON])));
        assert!(!ask(&known, None), "nobody knows where the icons are");
        let unread = Desk {
            ground: None,
            ..known.clone()
        };
        assert!(!ask(&unread, Some(&[ICON])), "nor what the wallpaper is");
        let solid = Desk {
            solid: true,
            ..known.clone()
        };
        assert!(!ask(&solid, Some(&[ICON])), "nothing shows through it");
        // The icon's name is there and Windows says there is no icon.
        assert!(!ask(&known, Some(&[])));
    }
}
