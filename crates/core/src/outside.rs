//! Words that come from outside: an event's title, a song's, a
//! notification, a window's, a commit's, the name of a repository or a game.
//! Anyone can send an invitation, and one word of 10,000 joined letters, as
//! in Arabic, stops a page for four seconds: the browser shapes the rest of
//! it anew for every place it could break, so twice as long takes four times
//! as long (KD-172). 500 take 15 ms. So what comes in is cut here, before
//! anything keeps it or shows it, and no page has to think of it.
//!
//! Only what is read. Links, paths and ids are left whole: cut, they lead
//! nowhere.

use serde::{Deserialize, Deserializer};

/// More than any widget, menu or toast has room for.
pub const MOST: usize = 500;

/// `text`, with "…" for what is over [`MOST`] characters.
#[must_use]
pub fn words(mut text: String) -> String {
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
    fn what_is_too_long_is_cut_between_two_letters() {
        for letter in ["a", "é", "日", "😀"] {
            let cut = words(letter.repeat(10_000));
            assert_eq!(cut, letter.repeat(MOST) + "…");
        }
        let gap = "a".repeat(MOST - 1) + " b and more";
        assert_eq!(words(gap), "a".repeat(MOST - 1) + "…");
    }
}
