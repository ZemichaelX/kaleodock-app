//! The tray's input language tile (Figma "Tray language" 462:27428 and
//! "Language flyout" 462:27482): "ENG" over "US", shown only when more
//! than one keyboard layout is installed. A click opens the list of the
//! installed layouts with a tick on the active one; picking one switches
//! the app in front to it, as Win + Space does. Windows' own Win + Space
//! is left alone, and the tile follows it.
//!
//! The hidden taskbar was the only place Windows showed this. The layouts
//! are read from Windows when it says they changed (`win::language`):
//! nothing is polled, and Kaleo installs, removes and reorders nothing.

use serde::{Deserialize, Serialize};

/// One installed keyboard layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    /// Windows' handle for it (its low 32 bits, which is all of it).
    pub id: u32,
    /// "ENG": the language, three letters.
    pub short: String,
    /// "US": the region, or empty where the language has none.
    pub region: String,
    /// "EN": the language, two letters, for the list's badge.
    pub badge: String,
    /// "English (United States)".
    pub name: String,
    /// "US keyboard", "AZERTY", "Ethiopic, phonetic".
    pub keyboard: String,
}

/// The installed layouts, in Windows' order, and the one the app in
/// front types in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub layouts: Vec<Layout>,
    pub active: Option<u32>,
}

impl View {
    /// The tile is there only with a choice to make: with one layout
    /// installed there is nothing to show or switch.
    #[must_use]
    pub fn shown(&self) -> bool {
        self.layouts.len() > 1
    }

    /// The layout the tile names: the active one, or the first while
    /// Windows names none (no window in front).
    #[must_use]
    pub fn current(&self) -> Option<&Layout> {
        self.active
            .and_then(|active| self.layouts.iter().find(|layout| layout.id == active))
            .or_else(|| self.layouts.first())
    }
}

/// The window whose input language the tile speaks of: the one in front
/// when it is another app's (`front` is the window and whether it is
/// Kaleo's own). While one of Kaleo's own is in front (the dock was
/// clicked, the list is open) or none is, it is still the `last` other
/// app's: the user is about to go back to it, and a pick in the list is
/// meant for it.
#[must_use]
pub fn subject<W>(front: Option<(W, bool)>, last: Option<W>) -> Option<W> {
    match front {
        Some((window, false)) => Some(window),
        Some((_, true)) | None => last,
    }
}

/// Letters only, upper case, at most `most`.
fn code(text: &str, most: usize) -> String {
    text.chars()
        .filter(char::is_ascii_alphabetic)
        .take(most)
        .map(|letter| letter.to_ascii_uppercase())
        .collect()
}

/// "ENG" from Windows' three-letter name for the language ("eng").
#[must_use]
pub fn short(three_letters: &str) -> String {
    code(three_letters, 3)
}

/// "EN" from Windows' two-letter name for the language ("en").
#[must_use]
pub fn badge(two_letters: &str) -> String {
    code(two_letters, 2)
}

/// "US" from Windows' name for the region ("US"); empty for one that is
/// not two or three letters (a number, as for "Latin America", says
/// nothing on a tile).
#[must_use]
pub fn region(name: &str) -> String {
    let letters = code(name, 3);
    if letters.len() == name.trim().len() && letters.len() >= 2 {
        letters
    } else {
        String::new()
    }
}

/// The layout's own name as the list shows it under the language. A name
/// that is only a region's letters ("US", "UK") says "US keyboard";
/// anything longer is Windows' name for it, as it is.
#[must_use]
pub fn keyboard(layout_name: &str) -> String {
    let name = layout_name.trim();
    let letters_only =
        !name.is_empty() && name.len() <= 3 && name.chars().all(|c| c.is_ascii_uppercase());
    if letters_only {
        format!("{name} keyboard")
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(id: u32, short: &str) -> Layout {
        Layout {
            id,
            short: short.to_owned(),
            region: String::new(),
            badge: short.chars().take(2).collect(),
            name: short.to_owned(),
            keyboard: String::new(),
        }
    }

    #[test]
    fn the_tile_is_there_only_with_more_than_one_layout() {
        assert!(!View::default().shown());
        let one = View {
            layouts: vec![layout(0x0409_0409, "ENG")],
            active: Some(0x0409_0409),
        };
        assert!(!one.shown());
        let two = View {
            layouts: vec![layout(0x0409_0409, "ENG"), layout(0x040C_040C, "FRA")],
            active: Some(0x040C_040C),
        };
        assert!(two.shown());
        assert_eq!(
            two.current().map(|layout| layout.short.as_str()),
            Some("FRA")
        );
    }

    #[test]
    fn with_no_window_in_front_the_tile_names_the_first_layout() {
        let view = View {
            layouts: vec![layout(1, "ENG"), layout(2, "AMH")],
            active: None,
        };
        assert_eq!(view.current().map(|layout| layout.id), Some(1));
        // And one Windows no longer lists is not named.
        let gone = View {
            active: Some(9),
            ..view
        };
        assert_eq!(gone.current().map(|layout| layout.id), Some(1));
    }

    #[test]
    fn with_kaleo_in_front_the_tile_still_speaks_of_the_last_other_app() {
        // Another app's window in front: that one, whatever came before.
        assert_eq!(subject(Some((7, false)), Some(3)), Some(7));
        assert_eq!(subject(Some((7, false)), None), Some(7));
        // The dock or the list in front: the app the user came from.
        assert_eq!(subject(Some((1, true)), Some(3)), Some(3));
        // Nothing in front for a moment: the same.
        assert_eq!(subject(None, Some(3)), Some(3));
        // And with no other app seen yet, none.
        assert_eq!(subject(Some((1, true)), None::<i32>), None);
    }

    #[test]
    fn the_codes_are_windows_own_letters_in_capitals() {
        assert_eq!(short("eng"), "ENG");
        assert_eq!(short("amh"), "AMH");
        assert_eq!(badge("en"), "EN");
        assert_eq!(badge("fr"), "FR");
        assert_eq!(region("US"), "US");
        assert_eq!(region("et"), "ET");
        // A region Windows names by number, or by nothing.
        assert_eq!(region("419"), "");
        assert_eq!(region(""), "");
    }

    #[test]
    fn a_layout_named_by_letters_alone_says_keyboard() {
        assert_eq!(keyboard("US"), "US keyboard");
        assert_eq!(keyboard("UK"), "UK keyboard");
        assert_eq!(keyboard("AZERTY"), "AZERTY");
        assert_eq!(
            keyboard("United States-International"),
            "United States-International"
        );
        assert_eq!(keyboard(" French "), "French");
        assert_eq!(keyboard(""), "");
    }
}
