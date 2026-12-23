//! Where each app's mirrored tray icon goes: in the dock's tray or in
//! Hidden icons (Figma 462:27334), in the order the user dragged them.
//!
//! This is Kaleo's own list, kept in settings.json. Windows' own settings
//! for its tray (which icons it shows on the taskbar) are only read, never
//! written. An icon is known by its program (as Windows stored it for the
//! icon), so it keeps its place when the app or Explorer restarts. An icon
//! the list doesn't have yet shows in the dock, after the ones it has.

use serde::{Deserialize, Serialize};

/// The most icons each list remembers. Icons there now always count; the
/// ones whose app isn't running are forgotten oldest first past this.
pub const REMEMBERED: usize = 64;

/// The two lists, each in the user's order. A key is in at most one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct TrayPlaces {
    /// In the dock's tray.
    pub shown: Vec<String>,
    /// In Hidden icons.
    pub hidden: Vec<String>,
}

/// Which list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Shown,
    Hidden,
}

/// The icons there are now, by their index in Explorer's list, as the dock
/// shows them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arranged {
    pub shown: Vec<usize>,
    pub hidden: Vec<usize>,
}

/// Lays out the icons there are now (`keys`, in Explorer's order) by the
/// saved places: the hidden ones in Hidden icons in their saved order; the
/// rest in the dock, those it knows in their saved order and then any new
/// ones in Explorer's order.
#[must_use]
pub fn arrange(keys: &[&str], places: &TrayPlaces) -> Arranged {
    let rank = |list: &[String], key: &str| list.iter().position(|saved| saved == key);
    let mut hidden: Vec<(usize, usize)> = keys
        .iter()
        .enumerate()
        .filter_map(|(at, key)| rank(&places.hidden, key).map(|rank| (rank, at)))
        .collect();
    hidden.sort_unstable();
    let mut shown: Vec<(usize, usize)> = keys
        .iter()
        .enumerate()
        .filter(|(_, key)| rank(&places.hidden, key).is_none())
        .map(|(at, key)| (rank(&places.shown, key).unwrap_or(usize::MAX), at))
        .collect();
    // Stable on Explorer's order for the new ones (all `usize::MAX`).
    shown.sort_by_key(|&(rank, _)| rank);
    Arranged {
        shown: shown.into_iter().map(|(_, at)| at).collect(),
        hidden: hidden.into_iter().map(|(_, at)| at).collect(),
    }
}

/// The places after `key` moved to `index` in `list`. `shown` and `hidden`
/// are the keys there are now, as the dock shows them (see [`arrange`]);
/// `saved` also remembers apps that aren't running, which keep their list
/// and go after the ones there now.
#[must_use]
pub fn moved(
    saved: &TrayPlaces,
    shown: &[&str],
    hidden: &[&str],
    key: &str,
    list: List,
    index: usize,
) -> TrayPlaces {
    let present = |candidate: &str| shown.contains(&candidate) || hidden.contains(&candidate);
    let without = |keys: &[&str]| -> Vec<String> {
        keys.iter()
            .filter(|candidate| **candidate != key)
            .map(|candidate| (*candidate).to_owned())
            .collect()
    };
    let mut next_shown = without(shown);
    let mut next_hidden = without(hidden);
    let target = match list {
        List::Shown => &mut next_shown,
        List::Hidden => &mut next_hidden,
    };
    target.insert(index.min(target.len()), key.to_owned());
    let absent = |keys: &[String]| -> Vec<String> {
        keys.iter()
            .filter(|candidate| candidate.as_str() != key && !present(candidate))
            .cloned()
            .collect()
    };
    let mut kept_shown = absent(&saved.shown);
    kept_shown.retain(|candidate| !saved.hidden.contains(candidate));
    remember(&mut next_shown, kept_shown);
    remember(&mut next_hidden, absent(&saved.hidden));
    TrayPlaces {
        shown: next_shown,
        hidden: next_hidden,
    }
}

/// `list` then as many of `absent` as fit in [`REMEMBERED`], in order.
fn remember(list: &mut Vec<String>, absent: Vec<String>) {
    let room = REMEMBERED.saturating_sub(list.len());
    list.extend(absent.into_iter().take(room));
}

/// One key per icon: `program` (lower case) for an icon Windows has a
/// record of, else its first tooltip. A program with more than one icon
/// counts them: the second is `program#2`.
#[must_use]
pub fn keys(icons: &[(Option<&str>, &str)]) -> Vec<String> {
    let mut made: Vec<String> = Vec::with_capacity(icons.len());
    for (program, first_tooltip) in icons {
        let base = match program {
            Some(program) if !program.is_empty() => program.to_lowercase(),
            _ => format!("tooltip:{first_tooltip}"),
        };
        let mut key = base.clone();
        let mut nth = 1;
        while made.contains(&key) {
            nth += 1;
            key = format!("{base}#{nth}");
        }
        made.push(key);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(shown: &[&str], hidden: &[&str]) -> TrayPlaces {
        TrayPlaces {
            shown: shown.iter().map(|key| (*key).to_owned()).collect(),
            hidden: hidden.iter().map(|key| (*key).to_owned()).collect(),
        }
    }

    #[test]
    fn with_nothing_saved_every_icon_shows_in_explorers_order() {
        let arranged = arrange(&["steam", "onedrive", "discord"], &TrayPlaces::default());
        assert_eq!(arranged.shown, [0, 1, 2]);
        assert!(arranged.hidden.is_empty());
    }

    #[test]
    fn saved_places_win_and_new_icons_follow_in_the_dock() {
        let saved = places(&["discord", "steam"], &["obs", "onedrive"]);
        let arranged = arrange(
            &["steam", "onedrive", "new", "discord", "obs", "later"],
            &saved,
        );
        assert_eq!(arranged.shown, [3, 0, 2, 5]);
        assert_eq!(arranged.hidden, [4, 1]);
    }

    #[test]
    fn a_key_in_both_lists_counts_as_hidden() {
        let saved = places(&["steam"], &["steam"]);
        let arranged = arrange(&["steam"], &saved);
        assert!(arranged.shown.is_empty());
        assert_eq!(arranged.hidden, [0]);
    }

    #[test]
    fn hiding_puts_the_icon_where_it_was_dropped() {
        let next = moved(
            &TrayPlaces::default(),
            &["steam", "onedrive", "discord"],
            &["obs", "slack"],
            "onedrive",
            List::Hidden,
            1,
        );
        assert_eq!(
            next,
            places(&["steam", "discord"], &["obs", "onedrive", "slack"])
        );
    }

    #[test]
    fn showing_and_reordering_work_the_same_way() {
        let shown = moved(
            &TrayPlaces::default(),
            &["steam"],
            &["obs", "slack"],
            "slack",
            List::Shown,
            0,
        );
        assert_eq!(shown, places(&["slack", "steam"], &["obs"]));
        let reordered = moved(
            &shown,
            &["slack", "steam"],
            &["obs"],
            "slack",
            List::Shown,
            9,
        );
        assert_eq!(reordered, places(&["steam", "slack"], &["obs"]));
    }

    #[test]
    fn apps_that_are_not_running_keep_their_list() {
        let saved = places(&["teams", "steam"], &["zoom", "obs"]);
        let next = moved(&saved, &["steam"], &["obs"], "steam", List::Hidden, 0);
        assert_eq!(next, places(&["teams"], &["steam", "obs", "zoom"]));
    }

    #[test]
    fn the_lists_forget_absent_apps_past_the_limit() {
        let many: Vec<String> = (0..REMEMBERED * 2).map(|n| format!("gone{n}")).collect();
        let saved = TrayPlaces {
            shown: many,
            hidden: Vec::new(),
        };
        let next = moved(&saved, &["steam"], &[], "steam", List::Hidden, 0);
        assert_eq!(next.shown.len(), REMEMBERED);
        assert_eq!(next.shown.first().map(String::as_str), Some("gone0"));
        assert_eq!(next.hidden, ["steam"]);
    }

    #[test]
    fn keys_are_the_program_else_the_first_tooltip_each_once() {
        let made = keys(&[
            (Some(r"C:\Steam\Steam.exe"), "Steam"),
            (None, "Kaleo test icon"),
            (Some(r"C:\Steam\Steam.exe"), "Steam friends"),
            (Some(""), "No program"),
        ]);
        assert_eq!(
            made,
            [
                r"c:\steam\steam.exe",
                "tooltip:Kaleo test icon",
                r"c:\steam\steam.exe#2",
                "tooltip:No program"
            ]
        );
    }
}
