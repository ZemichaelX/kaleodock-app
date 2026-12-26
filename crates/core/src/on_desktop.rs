//! Where the widgets' window belongs in the order of windows: right on the
//! desktop, wherever Windows has that (`win::desktop_layer` reads the order
//! and moves the window).
//!
//! Most of the time the desktop is the lowest window there is, and the
//! widgets are the lowest but one. "Show desktop" (Win+D, the strip at the
//! dock's end) lifts the desktop over every window instead, so a window kept
//! at the bottom was under it and all widgets were gone (KD-447).

/// A top-level window as the order needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// The widgets' own window.
    Widgets,
    /// A window of Windows' desktop: the icons, or the wallpaper.
    Desktop,
    /// Any other that is shown, on another virtual desktop too: it can come
    /// up where it is.
    Window,
    /// Not shown, or minimised: it comes up on top. Windows keeps minimised
    /// ones below the widgets, right on the desktop.
    Hidden,
}

/// What has to be done for the widgets to be right on the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// They are there.
    Right,
    /// They go under the window with this index in the order. `over`: the
    /// desktop was over them, else they were over some windows.
    Under { index: usize, over: bool },
    /// The desktop is the top window of all.
    Top,
    /// Windows has no desktop to be on (Explorer is starting again).
    Bottom,
}

/// Where the widgets go in `order`, the top window first. The upper one
/// counts where the desktop is two windows, icons and wallpaper.
#[must_use]
pub fn place(order: &[Layer]) -> Place {
    let Some(desktop) = order.iter().position(|layer| *layer == Layer::Desktop) else {
        return Place::Bottom;
    };
    let over = &order[..desktop];
    let right = over
        .iter()
        .rev()
        .find(|layer| **layer != Layer::Hidden)
        .is_some_and(|layer| *layer == Layer::Widgets);
    if right {
        return Place::Right;
    }
    let widgets = over.contains(&Layer::Widgets);
    over.iter()
        .rposition(|layer| *layer != Layer::Widgets)
        .map_or(Place::Top, |index| Place::Under {
            index,
            over: !widgets,
        })
}

#[cfg(test)]
mod tests {
    use super::Layer::{Desktop, Hidden, Widgets, Window};
    use super::*;

    /// What Windows makes of the answer.
    fn moved(order: &[Layer]) -> Vec<Layer> {
        let mut order: Vec<Option<Layer>> = order.iter().copied().map(Some).collect();
        let layers: Vec<Layer> = order.iter().copied().flatten().collect();
        let at = match place(&layers) {
            Place::Right => return layers,
            Place::Under { index, .. } => index + 1,
            Place::Top => 0,
            Place::Bottom => order.len(),
        };
        for layer in &mut order {
            if *layer == Some(Widgets) {
                *layer = None;
            }
        }
        order.insert(at, Some(Widgets));
        order.into_iter().flatten().collect()
    }

    #[test]
    fn under_every_app_and_on_the_desktop_nothing_is_to_be_done() {
        assert_eq!(place(&[Window, Window, Widgets, Desktop]), Place::Right);
        assert_eq!(place(&[Window, Widgets, Hidden, Desktop]), Place::Right);
        assert_eq!(place(&[Widgets, Desktop]), Place::Right);
        assert_eq!(place(&[Window, Widgets, Desktop, Desktop]), Place::Right);
    }

    /// KD-447: Win+D lifts the desktop over the apps, and the widgets, which
    /// were the lowest but one, are under both.
    #[test]
    fn they_go_up_with_the_desktop() {
        let shown = [Window, Desktop, Window, Window, Widgets];
        assert_eq!(
            place(&shown),
            Place::Under {
                index: 0,
                over: true
            }
        );
        let up = moved(&shown);
        assert_eq!(up, [Window, Widgets, Desktop, Window, Window]);
        assert_eq!(place(&up), Place::Right, "and stay there");
    }

    /// Nothing open: there is only the desktop to come over them.
    #[test]
    fn they_go_up_with_no_window_open_too() {
        assert_eq!(
            moved(&[Window, Desktop, Widgets]),
            [Window, Widgets, Desktop]
        );
        assert_eq!(place(&[Desktop, Widgets]), Place::Top);
    }

    /// The second Win+D: the desktop goes down again, and the apps are over
    /// the widgets at once.
    #[test]
    fn they_go_down_with_the_desktop() {
        let back = [Window, Widgets, Window, Window, Desktop];
        assert_eq!(
            place(&back),
            Place::Under {
                index: 3,
                over: false
            }
        );
        assert_eq!(moved(&back), [Window, Window, Window, Widgets, Desktop]);
    }

    /// A window opened while the desktop is up is over the widgets, whether
    /// Windows leaves the desktop up or not.
    #[test]
    fn a_new_window_is_over_them() {
        assert_eq!(
            place(&[Window, Window, Widgets, Desktop, Window]),
            Place::Right
        );
        assert_eq!(
            moved(&[Widgets, Window, Desktop]),
            [Window, Widgets, Desktop]
        );
    }

    /// The widgets' own window is new, or not shown yet.
    #[test]
    fn a_window_that_is_not_in_the_order_yet_gets_its_place() {
        assert_eq!(
            moved(&[Window, Desktop, Window]),
            [Window, Widgets, Desktop, Window]
        );
    }

    /// Between Explorer's end and its new start.
    #[test]
    fn without_a_desktop_they_are_at_the_bottom() {
        assert_eq!(place(&[Window, Widgets, Window]), Place::Bottom);
        assert_eq!(place(&[]), Place::Bottom);
    }
}
