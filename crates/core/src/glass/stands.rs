//! Which windows count as something behind a glass (KD-496).
//!
//! The dock took its tone from the topmost window the taskbar shows. An
//! Open or Save dialog, a tool window or a picture-in-picture video is none
//! of those, and it lies behind the glass all the same. So here every
//! window counts that can be seen there: whichever program's, whatever its
//! size. Left out is what nobody takes for a window behind the dock: clear
//! overlays, what the pointer goes through, menus and name labels, Windows'
//! own panes, and Kaleo's own surfaces but for Settings and the license
//! window.
//!
//! Which app window is there is another question
//! ([`crate::win::behind::under`]), and stays one.

use super::Under;
use crate::appbar::Rect;

/// How a window is blended with what is under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Not at all, or evenly and not at nothing.
    Solid,
    /// Evenly at nothing: none of it can be seen.
    Clear,
    /// By an alpha of its own for each pixel, or by the graphics card alone:
    /// nobody can say where it is clear.
    PerPixel,
}

/// Whose window it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Another,
    /// Kaleo's, and a person works in it as in an app's: Settings, the
    /// license window.
    OursOpen,
    /// Any other of Kaleo's: the dock, the Island, widgets, menus, panels.
    Ours,
}

/// What Windows can be asked about a window. The rule asks in the order of
/// what the answers cost, and no more than it needs.
pub trait Asked {
    /// Shown and not minimised.
    fn shown(&self) -> bool;
    /// What Windows draws of it.
    fn frame(&self) -> Option<Rect>;
    /// The pointer goes through it.
    fn click_through(&self) -> bool;
    fn layer(&self) -> Layer;
    /// The taskbar shows it, as an app's own window.
    fn is_an_apps(&self) -> bool;
    /// It covers the whole of the screen it is on.
    fn fills_a_screen(&self) -> bool;
    /// The desktop, a taskbar, or a pane Windows opens over everything.
    fn is_the_shells(&self) -> bool;
    /// The name of its class.
    fn class(&self) -> String;
    /// On another virtual desktop, or kept from the screen.
    fn cloaked(&self) -> bool;
    fn whose(&self) -> Whose;
}

/// What Windows tells about a window, as far as it matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// It moved, changed its size, was hidden or closed.
    Moved,
    /// It was shown.
    Shown,
    /// It came to the front, was minimised or restored, went to another
    /// virtual desktop or back, or was let go of after a move by hand.
    Changed,
}

/// Whether `news` of a window can change what lies behind a glass.
/// `followed`: it is one of those the glass follows. Settings and the
/// license window are heard as any app's window is (KD-516); the dock, the
/// Island and the other surfaces of Kaleo never stand behind a glass, so
/// nothing of theirs is news. Another program's window that is shown gets
/// here by another way ([`crate::win::behind`]).
pub fn is_news(news: News, followed: bool, whose: impl FnOnce() -> Whose) -> bool {
    followed
        || match news {
            News::Moved => false,
            News::Shown => whose() == Whose::OursOpen,
            News::Changed => whose() != Whose::Ours,
        }
}

/// A menu or a name label: there for a moment, and gone before the dock
/// could take another look.
fn passes_by(class: &str) -> bool {
    matches!(class, "#32768" | "tooltips_class32")
}

/// The frame of `window` where it stands behind `place`, or anywhere with
/// `None`. `None` for one that doesn't count.
pub fn stands(window: &impl Asked, place: Option<Rect>) -> Option<Rect> {
    if !window.shown() {
        return None;
    }
    let frame = window
        .frame()
        .filter(|frame| place.is_none_or(|place| frame.intersection(&place).is_some()))?;
    if window.click_through() {
        return None;
    }
    match window.layer() {
        Layer::Clear => return None,
        // A recorder's or a graphics card's overlay lies over the whole
        // screen for as long as it runs, and is clear. An app that draws its
        // own frame is blended like that too, and fills the screen when it
        // is maximised: that one has its button on the taskbar.
        Layer::PerPixel if window.fills_a_screen() && !window.is_an_apps() => return None,
        Layer::PerPixel | Layer::Solid => {}
    }
    let counts = !window.is_the_shells()
        && !passes_by(&window.class())
        && !window.cloaked()
        && window.whose() != Whose::Ours;
    counts.then_some(frame)
}

/// The place a window has to reach to count behind a dock Windows keeps clear
/// of (Hide on Never, KD-524): its `glass` without the outer `by` pixels. One
/// that only touches it changes nothing of how the dock looks.
#[must_use]
pub const fn well_within(glass: Rect, by: i32) -> Rect {
    Rect {
        left: glass.left + by,
        top: glass.top + by,
        right: glass.right - by,
        bottom: glass.bottom - by,
    }
}

/// What of a window that is found there counts then. One in full size never
/// does: Windows ends it at the dock's band, and what still lies there is on
/// its way (a start, a new size). The dock would turn its ink and back.
#[must_use]
pub fn in_the_band(found: Option<Under>, full_size: impl FnOnce(isize) -> bool) -> Option<Under> {
    found.filter(|(window, _)| !full_size(*window))
}

/// Whether another window may be seen through it: a gadget, a recorder's
/// bar. An app that draws its own frame is blended like that too, and is
/// taken for what it is, a window.
pub fn lets_through(window: &impl Asked) -> bool {
    window.layer() == Layer::PerPixel && !window.is_an_apps()
}

/// What of `windows`, the topmost first, stands behind `place`: the first
/// one, or, where that lets others through, all of them down to the first
/// that doesn't. Two answers that are equal are the same windows at the same
/// places; the frame is the lowest one's, that what is seen there is mostly
/// of.
pub fn behind<W: Asked>(
    windows: impl IntoIterator<Item = (isize, W)>,
    place: Rect,
) -> Option<(isize, Rect)> {
    let mut found = None;
    for (handle, window) in windows {
        let Some(frame) = stands(&window, Some(place)) else {
            continue;
        };
        let name = found.map_or(handle, |(over, its)| together(over, its, handle));
        found = Some((name, frame));
        if !lets_through(&window) {
            break;
        }
    }
    found
}

/// The frames of all of `windows` that stand behind `place`.
pub fn all_behind<W: Asked>(windows: impl IntoIterator<Item = W>, place: Rect) -> Vec<Rect> {
    let windows = windows.into_iter();
    windows
        .filter_map(|window| stands(&window, Some(place)))
        .collect()
}

/// One name for a window and those `over` it.
fn together(over: isize, its: Rect, handle: isize) -> isize {
    [its.left, its.top, its.right, its.bottom]
        .into_iter()
        .map(|side| isize::try_from(side).unwrap_or_default())
        .chain([handle])
        .fold(over, |name, part| {
            name.wrapping_mul(1_000_003).wrapping_add(part)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const DOCK: Rect = Rect {
        left: 460,
        top: 1010,
        right: 1460,
        bottom: 1072,
    };
    const SCREEN: Rect = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    /// An Open dialog, with its lower edge behind the dock.
    const DIALOG: Rect = Rect {
        left: 500,
        top: 560,
        right: 1100,
        bottom: 1040,
    };

    struct Window {
        frame: Option<Rect>,
        layer: Layer,
        class: &'static str,
        whose: Whose,
        /// What else is true of it: `hidden`, `click-through`, `an app's`,
        /// `the shell's`, `cloaked`.
        is: &'static [&'static str],
        asked: RefCell<Vec<&'static str>>,
    }

    /// A dialog of another program behind the dock.
    fn dialog() -> Window {
        Window {
            frame: Some(DIALOG),
            layer: Layer::Solid,
            class: "#32770",
            whose: Whose::Another,
            is: &[],
            asked: RefCell::default(),
        }
    }

    impl Window {
        fn asked(&self, what: &'static str) {
            self.asked.borrow_mut().push(what);
        }

        fn counts(&self) -> bool {
            stands(self, Some(DOCK)).is_some()
        }
    }

    impl Asked for Window {
        fn shown(&self) -> bool {
            self.asked("shown");
            !self.is.contains(&"hidden")
        }
        fn frame(&self) -> Option<Rect> {
            self.asked("frame");
            self.frame
        }
        fn click_through(&self) -> bool {
            self.asked("style");
            self.is.contains(&"click-through")
        }
        fn layer(&self) -> Layer {
            self.asked("layer");
            self.layer
        }
        fn is_an_apps(&self) -> bool {
            self.is.contains(&"an app's")
        }
        fn fills_a_screen(&self) -> bool {
            self.frame == Some(SCREEN)
        }
        fn is_the_shells(&self) -> bool {
            self.asked("shell");
            self.is.contains(&"the shell's")
        }
        fn class(&self) -> String {
            self.asked("class");
            self.class.to_owned()
        }
        fn cloaked(&self) -> bool {
            self.asked("cloaked");
            self.is.contains(&"cloaked")
        }
        fn whose(&self) -> Whose {
            self.asked("whose");
            self.whose
        }
    }

    #[test]
    fn a_dialog_behind_the_dock_counts() {
        assert_eq!(stands(&dialog(), Some(DOCK)), Some(DIALOG));
    }

    #[test]
    fn one_beside_the_dock_does_not_but_stands_somewhere() {
        let beside = Window {
            frame: Some(Rect {
                bottom: DOCK.top,
                ..DIALOG
            }),
            ..dialog()
        };
        assert!(!beside.counts());
        assert!(stands(&beside, None).is_some());
    }

    /// Hide on Never (KD-524): a dialog dragged under the dock counts, one
    /// that only touches it doesn't, and a window in full size is on its way
    /// off the band.
    #[test]
    fn on_never_a_window_counts_once_it_reaches_well_into_the_glass() {
        let there = |bottom: i32, full: bool| {
            let window = Window {
                frame: Some(Rect { bottom, ..DIALOG }),
                ..dialog()
            };
            let found = behind([(7, window)], well_within(DOCK, 8));
            in_the_band(found, |window| window == 7 && full).is_some()
        };
        assert!(!there(DOCK.top, false), "beside it");
        assert!(!there(DOCK.top + 8, false), "only touches it");
        assert!(there(DOCK.top + 9, false));
        assert!(there(DIALOG.bottom, false));
        assert!(!there(DIALOG.bottom, true), "it still shrinks");
    }

    #[test]
    fn what_nobody_sees_does_not_count() {
        let hidden = Window {
            is: &["hidden"],
            ..dialog()
        };
        let elsewhere = Window {
            is: &["cloaked"],
            ..dialog()
        };
        let clear = Window {
            layer: Layer::Clear,
            ..dialog()
        };
        let nowhere = Window {
            frame: None,
            ..dialog()
        };
        for window in [hidden, elsewhere, clear, nowhere] {
            assert!(!window.counts());
        }
    }

    /// A player with rounded corners is blended pixel by pixel and counts.
    /// The same over the whole screen is an overlay.
    #[test]
    fn a_clear_overlay_over_the_screen_does_not_count() {
        let player = Window {
            layer: Layer::PerPixel,
            ..dialog()
        };
        assert!(player.counts());
        let overlay = Window {
            frame: Some(SCREEN),
            layer: Layer::PerPixel,
            ..dialog()
        };
        assert!(!overlay.counts());
        let maximised = Window {
            is: &["an app's"],
            ..overlay
        };
        assert!(maximised.counts());
        let through = Window {
            is: &["click-through"],
            ..dialog()
        };
        assert!(!through.counts());
        let film = Window {
            frame: Some(SCREEN),
            ..dialog()
        };
        assert!(film.counts());
    }

    #[test]
    fn menus_labels_and_the_shell_do_not_count() {
        for class in ["#32768", "tooltips_class32"] {
            let passing = Window { class, ..dialog() };
            assert!(!passing.counts(), "{class}");
        }
        let start = Window {
            is: &["the shell's"],
            ..dialog()
        };
        assert!(!start.counts());
    }

    #[test]
    fn of_kaleos_own_only_settings_and_the_license_window_count() {
        let settings = Window {
            whose: Whose::OursOpen,
            ..dialog()
        };
        assert!(settings.counts());
        let dock = Window {
            whose: Whose::Ours,
            ..dialog()
        };
        assert!(!dock.counts());
    }

    /// A gadget that stays on top hid from the dock what comes and goes
    /// under it: the topmost window was the same one all the time.
    #[test]
    fn a_window_under_a_gadget_is_news() {
        let gadget = |left: i32| Window {
            frame: Some(Rect { left, ..DIALOG }),
            layer: Layer::PerPixel,
            ..dialog()
        };
        let app = |is: &'static [&'static str], layer| Window {
            frame: Some(SCREEN),
            layer,
            is,
            ..dialog()
        };
        let solid = || app(&["an app's"], Layer::Solid);
        let see = |windows: Vec<(isize, Window)>| behind(windows, DOCK);
        assert_eq!(see(vec![]), None);
        let alone = see(vec![(7, gadget(500))]);
        assert_eq!(alone.map(|(_, frame)| frame), gadget(500).frame);
        let over = see(vec![(7, gadget(500)), (8, solid())]);
        assert_eq!(over.map(|(_, frame)| frame), Some(SCREEN));
        // Each change is another answer, and none is the same one.
        let answers = [
            alone,
            over,
            see(vec![(7, gadget(500)), (9, solid())]),
            see(vec![(7, gadget(501)), (8, solid())]),
            see(vec![(6, gadget(500)), (8, solid())]),
            see(vec![(8, solid())]),
        ];
        for (nth, one) in answers.iter().enumerate() {
            assert!(!answers[..nth].contains(one), "{nth}: {one:?}");
        }
        assert_eq!(over, see(vec![(7, gadget(500)), (8, solid())]));
        // What is under a window nobody sees through is nobody's business,
        // and an app that draws its own frame is one.
        for layer in [Layer::Solid, Layer::PerPixel] {
            let first = || app(&["an app's"], layer);
            let one = see(vec![(8, first())]);
            assert_eq!(see(vec![(8, first()), (9, solid())]), one);
        }
    }

    /// Most windows are somewhere else, and nothing more is asked of them.
    #[test]
    fn a_window_elsewhere_costs_two_questions() {
        let elsewhere = Window {
            frame: Some(Rect {
                bottom: DOCK.top,
                ..DIALOG
            }),
            ..dialog()
        };
        assert!(!elsewhere.counts());
        assert_eq!(*elsewhere.asked.borrow(), ["shown", "frame"]);
    }

    /// Settings that came under the Island was never heard: the Island kept
    /// the bare desktop's look over it (KD-516).
    #[test]
    fn settings_and_the_license_window_are_heard_as_an_apps_window_is() {
        for whose in [Whose::Another, Whose::OursOpen] {
            assert!(is_news(News::Changed, false, || whose), "{whose:?}");
        }
        assert!(is_news(News::Shown, false, || Whose::OursOpen));
        for news in [News::Moved, News::Shown, News::Changed] {
            // Minimised it is no open window any more, and heard all the same.
            assert!(is_news(news, true, || Whose::Ours), "{news:?}");
        }
    }

    #[test]
    fn the_dock_the_island_and_the_menus_are_never_news() {
        for news in [News::Moved, News::Shown, News::Changed] {
            assert!(!is_news(news, false, || Whose::Ours), "{news:?}");
        }
    }

    /// Those are many, and most of them lie nowhere near the glass.
    #[test]
    fn a_move_of_a_window_that_is_not_followed_asks_windows_nothing() {
        assert!(!is_news(News::Moved, false, || unreachable!()));
    }
}
