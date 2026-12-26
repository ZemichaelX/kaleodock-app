//! The names of the desktop's icons behind a text (KD-462). Windows draws
//! them sharp behind Clear and Prism glass, so a name runs through the text
//! that lies on it, whatever its colours. Where one does, what is right
//! behind the text covers it (`src/styles/legible.css`, `data-backed`): in
//! the dock every tile, all alike; on a widget its lines. The glass between
//! them stays as clear as it is.
//!
//! Boxes in, yes or no out: `kaleo_core::win::desktop_icons` asks Windows
//! where the icons are.

use super::Rect;

/// How much of glass/guard's colour covers a name, in percent (`--kd-cover`):
/// the name stands out from its ground by 1.3:1 at most then, on any
/// picture and in either tone.
pub const NAME_COVER: u8 = 95;

/// How the desktop lays its icons out, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cells {
    /// From one icon to the next, across and down.
    pub spacing: (i32, i32),
    /// The icon's own picture: the least and the most it may be. Windows
    /// gives its size without saying in which scale.
    pub icon: (i32, i32),
    /// The height of a line of its name.
    pub line: i32,
}

impl Cells {
    /// The whole place of the icon whose picture is at `left`, `top`: the
    /// picture and two lines of its name, which is centred under it, and
    /// two lines more, as it shows its full length when it is selected.
    #[must_use]
    pub fn place(&self, left: i32, top: i32) -> Rect {
        let (across, down) = self.spacing;
        let (least, most) = self.icon;
        let side = |icon: i32| ((across - icon) / 2).max(0);
        Rect {
            left: left - side(least),
            top,
            right: left + most + side(most).max(side(least)),
            bottom: top + down.max(most) + 2 * self.line,
        }
    }
}

/// What is known of where the icons are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Known {
    /// Not answered yet, so nothing is covered: a cover that comes with the
    /// answer is one change, one that goes with it would be a flash.
    #[default]
    Asked,
    /// Windows has never said, and an icon may be anywhere.
    Silent,
    /// Where they are, or were when Windows last said.
    At(Vec<Rect>),
}

impl Known {
    /// Windows said where they are, or gave no answer (`None`): the last
    /// places stand then. `true` if that is news.
    pub fn hear(&mut self, icons: Option<Vec<Rect>>) -> bool {
        let next = match (icons, &*self) {
            (Some(icons), _) => Self::At(icons),
            (None, Self::At(_)) => return false,
            (None, _) => Self::Silent,
        };
        let news = *self != next;
        *self = next;
        news
    }

    /// For [`behind`].
    #[must_use]
    pub fn places(&self) -> Option<&[Rect]> {
        match self {
            Self::Asked => Some(&[]),
            Self::Silent => None,
            Self::At(icons) => Some(icons),
        }
    }
}

/// Whether one of `icons` lies behind one of `texts`. `None`: Windows didn't
/// say where they are, so one may.
#[must_use]
pub fn behind(icons: Option<&[Rect]>, texts: &[Rect]) -> bool {
    icons.is_none_or(|icons| {
        icons
            .iter()
            .any(|icon| texts.iter().any(|text| icon.intersection(text).is_some()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELLS: Cells = Cells {
        spacing: (120, 112),
        icon: (48, 60),
        line: 20,
    };

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn a_place_holds_the_picture_and_the_name_under_it() {
        assert_eq!(CELLS.place(36, 2), rect(0, 2, 132, 154));
        // A picture larger than its cell is still inside.
        let large = Cells {
            icon: (256, 256),
            ..CELLS
        };
        assert_eq!(large.place(10, 10), rect(10, 10, 266, 306));
    }

    #[test]
    fn a_text_on_a_name_is_seen_and_one_beside_it_not() {
        let icon = CELLS.place(36, 1000);
        let on_name = rect(20, 1100, 200, 1120);
        let beside = rect(140, 1100, 300, 1120);
        assert!(behind(Some(&[icon]), &[beside, on_name]));
        assert!(!behind(Some(&[icon]), &[beside]));
        assert!(!behind(Some(&[]), &[on_name]), "no icons, no names");
        assert!(!behind(Some(&[icon]), &[]));
    }

    #[test]
    fn what_windows_never_said_may_be_there() {
        let text = [rect(0, 0, 1, 1)];
        let mut known = Known::default();
        assert!(!behind(known.places(), &text), "asked, and nothing yet");
        assert!(known.hear(None));
        assert!(behind(known.places(), &text));
        assert!(!known.hear(None), "still silent is no news");
    }

    #[test]
    fn a_silent_explorer_leaves_the_last_places() {
        let (left, right) = (rect(0, 0, 10, 10), rect(90, 0, 100, 10));
        let mut known = Known::default();
        assert!(known.hear(Some(vec![left])));
        assert!(!known.hear(None), "no answer changes nothing");
        assert!(behind(known.places(), &[left]));
        assert!(!behind(known.places(), &[right]), "and covers nothing more");
        assert!(!known.hear(Some(vec![left])));
        assert!(known.hear(Some(vec![])), "hidden is an answer");
        assert!(!behind(known.places(), &[left]));
    }
}
