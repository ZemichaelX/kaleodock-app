//! Where the widgets' window belongs in the order of windows: right on the
//! desktop, wherever Windows has that (`win::desktop_layer` reads the order
//! and moves the window).
//!
//! Most of the time the desktop is the lowest window there is, and the
//! widgets are the lowest but one. "Show desktop" (Win+D, the strip at the
//! dock's end) lifts the desktop over every window instead, so a window kept
//! at the bottom was under it and all widgets were gone (KD-447).

use std::fmt::Write;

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
    /// Minimised. Windows puts it below the widgets, right on the desktop,
    /// and shows it there first when it comes back, before it goes on top.
    Minimised,
    /// Not shown: it comes up on top.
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
    /// The desktop is the lowest window, and they go to Windows' lowest
    /// place, right over it: no other window is asked to be there still when
    /// they go, as one on its way up would take them along (KD-482).
    Lowest,
    /// Windows has no desktop to be on (Explorer is starting again).
    Bottom,
}

/// The order for the log, the top window first: W the widgets, D the desktop,
/// a a window and m a minimised one. Of those that aren't shown only how many
/// are under the desktop is said.
#[must_use]
pub fn said(order: &[Layer]) -> String {
    let mut said: String = order
        .iter()
        .filter_map(|layer| match layer {
            Layer::Widgets => Some('W'),
            Layer::Desktop => Some('D'),
            Layer::Window => Some('a'),
            Layer::Minimised => Some('m'),
            Layer::Hidden => None,
        })
        .collect();
    let under = order
        .iter()
        .rev()
        .take_while(|layer| **layer != Layer::Desktop)
        .filter(|layer| **layer == Layer::Hidden)
        .count();
    if under > 0 && order.contains(&Layer::Desktop) {
        let _ = write!(said, "+{under}");
    }
    said
}

/// Whether the widgets lie over a window that can be seen. Over a minimised
/// one nobody sees where they are, nor that they go under it.
#[must_use]
pub fn over_a_window(order: &[Layer]) -> bool {
    order
        .iter()
        .take_while(|layer| **layer != Layer::Desktop)
        .skip_while(|layer| **layer != Layer::Widgets)
        .any(|layer| *layer == Layer::Window)
}

/// Where the widgets go in `order`, the top window first. The upper one
/// counts where the desktop is two windows, icons and wallpaper.
///
/// They go under the minimised windows too, while those are away: else one
/// that comes back is under them until they have moved, and that was seen
/// (KD-482).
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
    // The very last, hidden ones too: a lifted desktop may have nothing but
    // minimised windows under it, and Windows' lowest place is under those.
    if widgets && desktop + 1 == order.len() {
        return Place::Lowest;
    }
    over.iter()
        .rposition(|layer| *layer != Layer::Widgets)
        .map_or(Place::Top, |index| Place::Under {
            index,
            over: !widgets,
        })
}

#[cfg(test)]
mod tests {
    use super::Layer::{Desktop, Hidden, Minimised, Widgets, Window};
    use super::*;

    /// What Windows makes of the answer.
    fn moved(order: &[Layer]) -> Vec<Layer> {
        moved_late(order, None)
    }

    /// The same, with the window at `raised` brought to the top after the
    /// answer and before the widgets go.
    fn moved_late(order: &[Layer], raised: Option<usize>) -> Vec<Layer> {
        let answer = place(order);
        // Each window by its old index: it is that one the widgets go under.
        let mut now: Vec<usize> = (0..order.len()).collect();
        if let Some(raised) = raised {
            now.remove(raised);
            now.insert(0, raised);
        }
        let widgets = order.iter().position(|layer| *layer == Widgets);
        if answer == Place::Right {
            return now.into_iter().map(|window| order[window]).collect();
        }
        now.retain(|window| Some(*window) != widgets);
        let at = match answer {
            Place::Under { index, .. } => {
                now.iter().take_while(|window| **window != index).count() + 1
            }
            Place::Right | Place::Top => 0,
            // Windows keeps the desktop itself lower than its lowest.
            Place::Lowest => now
                .iter()
                .rposition(|window| order[*window] == Desktop)
                .unwrap_or(now.len()),
            Place::Bottom => now.len(),
        };
        let mut layers: Vec<Layer> = now.into_iter().map(|window| order[window]).collect();
        layers.insert(at, Widgets);
        layers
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
        assert_eq!(place(&back), Place::Lowest);
        assert_eq!(moved(&back), [Window, Window, Window, Widgets, Desktop]);
    }

    /// KD-482: Win+Shift+M brings the windows back one by one. Windows says
    /// that one is no longer minimised while it is still at the bottom,
    /// under the widgets, and then puts it on top. The widgets went under
    /// it and so came up with it, over every other window, for 4 to 8 ms.
    #[test]
    fn a_window_on_its_way_up_does_not_take_them_with_it() {
        let coming = [Window, Window, Widgets, Window, Desktop];
        assert_eq!(
            moved_late(&coming, Some(3)),
            [Window, Window, Window, Widgets, Desktop]
        );
        // Or the next one, still minimised as they looked.
        let next = [Window, Widgets, Window, Minimised, Desktop];
        assert_eq!(
            moved_late(&next, Some(3)),
            [Minimised, Window, Window, Widgets, Desktop]
        );
    }

    /// KD-482 again: a window that comes back is shown at its place first.
    /// Below the widgets that was under them, for as long as they took to
    /// hear of it. So they go below it while it is away, and nothing is left
    /// to be done as it comes.
    #[test]
    fn they_are_under_a_minimised_window_before_it_comes_back() {
        let away = [Widgets, Minimised, Hidden, Minimised, Desktop];
        assert_eq!(place(&away), Place::Lowest);
        assert!(!over_a_window(&away), "nobody sees them go");
        let under = moved(&away);
        assert_eq!(under, [Minimised, Hidden, Minimised, Widgets, Desktop]);
        assert_eq!(place(&under), Place::Right);
        let back: Vec<Layer> = under
            .into_iter()
            .map(|layer| if layer == Minimised { Window } else { layer })
            .collect();
        assert_eq!(place(&back), Place::Right);
        assert!(!over_a_window(&back));
        assert!(over_a_window(&[Widgets, Window, Desktop]));
        assert!(!over_a_window(&[Widgets, Desktop, Window]), "it is lifted");
    }

    /// With the desktop up they go under the minimised ones over it, and
    /// leave those under it alone.
    #[test]
    fn a_lifted_desktop_leaves_the_minimised_ones_under_it() {
        assert_eq!(
            place(&[Window, Widgets, Desktop, Window, Minimised]),
            Place::Right
        );
        assert_eq!(
            moved(&[Widgets, Minimised, Desktop, Window]),
            [Minimised, Widgets, Desktop, Window]
        );
    }

    /// The desktop is up and every window under it is minimised: the lowest
    /// place is under the desktop, and they would be gone.
    #[test]
    fn a_lifted_desktop_is_not_the_lowest_window() {
        assert_eq!(
            moved(&[Window, Widgets, Window, Desktop, Minimised, Hidden]),
            [Window, Window, Widgets, Desktop, Minimised, Hidden]
        );
    }

    /// Icons and wallpaper are two windows on some PCs. Windows' lowest place
    /// is between them there, under the icons' one.
    #[test]
    fn they_go_over_both_windows_of_the_desktop() {
        assert_eq!(
            moved(&[Window, Widgets, Window, Desktop, Desktop]),
            [Window, Window, Widgets, Desktop, Desktop]
        );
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

    #[test]
    fn the_log_says_the_order_and_no_name() {
        assert_eq!(said(&[Window, Hidden, Widgets, Minimised, Desktop]), "aWmD");
        assert_eq!(said(&[Widgets, Desktop, Hidden, Window, Hidden]), "WDa+2");
        assert_eq!(said(&[Window, Hidden]), "a");
    }

    /// Between Explorer's end and its new start.
    #[test]
    fn without_a_desktop_they_are_at_the_bottom() {
        assert_eq!(place(&[Window, Widgets, Window]), Place::Bottom);
        assert_eq!(place(&[]), Place::Bottom);
    }
}
