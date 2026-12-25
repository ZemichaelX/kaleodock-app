//! Words that come from outside: an event's title, a song's, a
//! notification, a window's, a commit's, the name of a repository or a game.
//! Anyone can send an invitation, and one word of 10,000 joined letters, as
//! in Arabic, stops a page for four seconds: the browser shapes the rest of
//! it anew for every place it could break, so twice as long takes four times
//! as long (KD-172). 500 take 15 ms. So what comes in is cut here, before
//! anything keeps it or shows it, and no page has to think of it.
//!
//! Marks that turn text round go too, here and nowhere else: one of them in a
//! title turns our own words after it, "Standup, in 5 min" into "nim 5 ni",
//! and in a file's name it makes `photo<mark>gpj.exe` look like a picture.
//!
//! Only what is read. Links, paths and ids are left whole: cut, they lead
//! nowhere.

use std::path::Path;

use serde::{Deserialize, Deserializer};

/// More than any widget, menu or toast has room for.
pub const MOST: usize = 500;

/// Whether `mark` turns the text after it round, or sets it apart, until
/// another one ends it. The marks that stand for one letter's direction
/// (U+200E, U+200F, U+061C) do nothing to what follows and stay: Arabic and
/// Hebrew are written with them.
const fn turns(mark: char) -> bool {
    matches!(mark, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Whether nothing is seen where `letter` is: a space, or one of the letters
/// that have no width or no ink.
fn is_blank(letter: char) -> bool {
    letter.is_whitespace()
        || letter.is_control()
        || matches!(letter, '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}'..='\u{200F}'
            | '\u{2060}'..='\u{2064}' | '\u{2800}' | '\u{3164}' | '\u{FEFF}')
}

/// `text` without the marks that turn it round, and with "…" for what is
/// over [`MOST`] characters. Empty where there would be nothing to see, so
/// that who shows it says so.
#[must_use]
pub fn words(mut text: String) -> String {
    text.retain(|letter| !turns(letter));
    if text.chars().all(is_blank) {
        return String::new();
    }
    // Most are far shorter: no need to count their letters.
    if text.len() <= MOST {
        return text;
    }
    if let Some((at, _)) = text.char_indices().nth(MOST) {
        text.truncate(at);
        text.truncate(text.trim_end().len());
        text.push('…');
    }
    text
}

/// The name of the file or folder at `path` as it is shown, or all of it for
/// a drive, which has none. Never to open it by: its path does that.
#[must_use]
pub fn file(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    words(name.to_string_lossy().into_owned())
}

/// [`words`] for a field of a JSON answer: `#[serde(deserialize_with = "outside::read")]`.
///
/// # Errors
///
/// If it is no text.
pub fn read<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    String::deserialize(from).map(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_person_writes_is_left_as_it_is() {
        for text in ["", "Standup", &"é".repeat(MOST)] {
            assert_eq!(words(text.to_owned()), text);
        }
    }

    #[test]
    fn nothing_from_outside_turns_our_words_round() {
        assert_eq!(words("Standup\u{202E}".to_owned()), "Standup");
        assert_eq!(words("photo\u{202E}gpj.exe".to_owned()), "photogpj.exe");
        let folder = Path::new("Downloads");
        assert_eq!(file(&folder.join("photo\u{202E}gpj.exe")), "photogpj.exe");
        assert_eq!(file(Path::new("/")), "/");
        assert_eq!(
            words("\u{2067}لقاء\u{2069} \u{202B}أحمد\u{202C}".to_owned()),
            "لقاء أحمد"
        );
        assert_eq!(words("\u{2066}\u{2069}".to_owned()), "");
        // One letter's own direction is part of how these are written.
        for text in ["C++\u{200F} مع", "שלום\u{200E}!", "\u{061C}٥٠٪"] {
            assert_eq!(words(text.to_owned()), text);
        }
        let long = "\u{202E}".repeat(MOST) + &"a".repeat(MOST);
        assert_eq!(words(long), "a".repeat(MOST));
    }

    #[test]
    fn a_name_nobody_can_see_is_no_name() {
        for text in [
            "\u{200B}",
            " \t\u{A0}",
            "\u{202E}\u{FEFF}\u{2069}",
            "\u{3164}",
        ] {
            assert_eq!(words(text.to_owned()), "");
        }
        assert_eq!(words("\u{200B}a ".to_owned()), "\u{200B}a ");
    }

    #[test]
    fn what_is_too_long_is_cut_between_two_letters() {
        for letter in ["a", "é", "日", "😀"] {
            let cut = words(letter.repeat(10_000));
            assert_eq!(cut, letter.repeat(MOST) + "…");
        }
        let gap = "a".repeat(MOST - 1) + " b and more";
        assert_eq!(words(gap), "a".repeat(MOST - 1) + "…");
    }
}
