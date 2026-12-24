//! The user's own folder: which of its pictures is up, and when the next
//! one is due.

use std::cmp::Ordering;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Pictures Windows can show as a wallpaper on every PC.
const KINDS: [&str; 6] = ["jpg", "jpeg", "jfif", "png", "bmp", "dib"];
/// A folder with more shows its first ones only.
pub const MOST: usize = 2_000;

/// How often the folder's next picture comes up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Every {
    Never,
    HalfHour,
    Hour,
    /// To start: a folder of pictures is chosen to see them all.
    #[default]
    Day,
}

impl Every {
    #[must_use]
    pub const fn ms(self) -> Option<u64> {
        match self {
            Self::Never => None,
            Self::HalfHour => Some(30 * 60_000),
            Self::Hour => Some(60 * 60_000),
            Self::Day => Some(24 * 60 * 60_000),
        }
    }
}

/// What is in the folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pictures {
    /// File names, in the order File Explorer shows them.
    pub names: Vec<String>,
    /// How many more are only online (OneDrive): reading one would download
    /// it, so they are left out.
    pub online: usize,
}

/// The pictures in `dir` itself, not in the folders in it. No file is
/// opened.
pub fn pictures(dir: &Path) -> io::Result<Pictures> {
    let mut found = Pictures::default();
    for entry in fs::read_dir(dir)?.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let kind = name.rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
        if name.starts_with('.') || !kind.is_some_and(|kind| KINDS.contains(&kind.as_str())) {
            continue;
        }
        let Ok(about) = entry.metadata() else {
            continue;
        };
        if about.is_dir() || hidden(&about) {
            continue;
        }
        if only_online(&about) {
            found.online += 1;
        } else {
            found.names.push(name);
        }
    }
    found.names.sort_by(|a, b| natural(a, b));
    found.names.truncate(MOST);
    Ok(found)
}

#[cfg(windows)]
fn attributes(about: &fs::Metadata, any: u32) -> bool {
    use std::os::windows::fs::MetadataExt;
    about.file_attributes() & any != 0
}

#[cfg(windows)]
fn hidden(about: &fs::Metadata) -> bool {
    // FILE_ATTRIBUTE_HIDDEN and FILE_ATTRIBUTE_SYSTEM.
    attributes(about, 0x2 | 0x4)
}

#[cfg(windows)]
fn only_online(about: &fs::Metadata) -> bool {
    // FILE_ATTRIBUTE_OFFLINE, _RECALL_ON_OPEN and _RECALL_ON_DATA_ACCESS.
    attributes(about, 0x1000 | 0x4_0000 | 0x40_0000)
}

#[cfg(not(windows))]
fn hidden(_: &fs::Metadata) -> bool {
    false
}

#[cfg(not(windows))]
fn only_online(_: &fs::Metadata) -> bool {
    false
}

/// "2.jpg" before "10.jpg", and capitals don't matter.
fn natural(a: &str, b: &str) -> Ordering {
    let (one, other) = (parts(a), parts(b));
    one.cmp(&other).then_with(|| a.cmp(b))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    /// Its length without the zeros in front, then its digits.
    Number(usize, String),
    Text(String),
}

fn parts(name: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = name;
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let end = rest
            .find(|c: char| c.is_ascii_digit() != digits)
            .unwrap_or(rest.len());
        let (part, after) = rest.split_at(end);
        parts.push(if digits {
            let number = part.trim_start_matches('0');
            Part::Number(number.len(), number.to_owned())
        } else {
            Part::Text(part.to_lowercase())
        });
        rest = after;
    }
    parts
}

/// The picture that is up, kept across restarts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    /// Its file name.
    pub picture: Option<String>,
    /// Since when, ms since 1970.
    pub since_ms: u64,
    /// Which shuffled order this is; each time round has a new one.
    pub round: u64,
}

/// How a folder turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turning {
    pub every: Every,
    pub shuffle: bool,
}

impl Turn {
    /// Puts the picture up that belongs there at `now_ms`; true when that
    /// is another one than before. One that is gone makes way at once.
    pub fn go(&mut self, names: &[String], how: Turning, now_ms: u64) -> bool {
        let there = self
            .picture
            .as_ref()
            .is_some_and(|picture| names.contains(picture));
        // A clock set back would hold a picture for good.
        self.since_ms = self.since_ms.min(now_ms);
        if there && self.left_ms(how.every, now_ms) != Some(0) {
            return false;
        }
        let next = self.after(names, how.shuffle);
        let other = next != self.picture;
        self.picture = next;
        self.since_ms = now_ms;
        other
    }

    /// How long until the next one is due; none when it never is.
    #[must_use]
    pub fn left_ms(&self, every: Every, now_ms: u64) -> Option<u64> {
        let due = self.since_ms.min(now_ms).saturating_add(every.ms()?);
        Some(due.saturating_sub(now_ms))
    }

    /// The one after the one that is up, in the folder's order or this
    /// round's. A file added or taken away moves nothing else.
    fn after(&mut self, names: &[String], shuffle: bool) -> Option<String> {
        if !shuffle {
            let next = self.picture.as_deref().and_then(|up| {
                names
                    .iter()
                    .find(|name| natural(name, up) == Ordering::Greater)
            });
            return next.or_else(|| names.first()).cloned();
        }
        let up = self.picture.clone();
        let place = |round: u64, name: &str| {
            let mut hash = Sha256::new();
            hash.update(round.to_le_bytes());
            hash.update(name.as_bytes());
            <[u8; 32]>::from(hash.finalize())
        };
        if let Some(up) = &up {
            let here = place(self.round, up);
            let next = names
                .iter()
                .map(|name| (place(self.round, name), name))
                .filter(|(at, _)| *at > here)
                .min();
            if let Some((_, name)) = next {
                return Some(name.clone());
            }
            self.round = self.round.wrapping_add(1);
        }
        // A new round doesn't start with the one that just ended the last.
        names
            .iter()
            .filter(|name| names.len() == 1 || up.as_ref() != Some(*name))
            .min_by_key(|name| place(self.round, name))
            .cloned()
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    const HOUR: u64 = 60 * 60_000;
    const IN_ORDER: Turning = Turning {
        every: Every::Hour,
        shuffle: false,
    };
    const SHUFFLED: Turning = Turning {
        every: Every::Hour,
        shuffle: true,
    };

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    fn up(turn: &Turn) -> &str {
        turn.picture.as_deref().unwrap_or("none")
    }

    #[test]
    fn a_folder_gives_its_pictures_as_explorer_sorts_them() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "img10.jpg",
            "IMG2.JPG",
            "img1.png",
            "notes.txt",
            ".thumb.jpg",
            "Åre.bmp",
            "clip.mp4",
            "jpg",
        ] {
            fs::write(dir.path().join(name), "x").unwrap();
        }
        fs::create_dir(dir.path().join("more.jpg")).unwrap();
        let found = pictures(dir.path()).unwrap();
        assert_eq!(
            found.names,
            ["img1.png", "IMG2.JPG", "img10.jpg", "Åre.bmp"]
        );
        assert_eq!(found.online, 0);
        assert!(pictures(&dir.path().join("gone")).is_err());
    }

    #[test]
    fn numbers_sort_by_their_value() {
        let mut list = names(&[
            "a100.jpg", "a020.jpg", "a3.jpg", "a03.jpg", "b.jpg", "7.jpg",
        ]);
        list.sort_by(|a, b| natural(a, b));
        assert_eq!(
            list,
            [
                "7.jpg", "a03.jpg", "a3.jpg", "a020.jpg", "a100.jpg", "b.jpg"
            ]
        );
    }

    #[test]
    fn it_turns_in_order_and_starts_over() {
        let list = names(&["a.jpg", "b.jpg", "c.jpg"]);
        let mut turn = Turn::default();
        let mut now = 5 * HOUR;
        assert!(turn.go(&list, IN_ORDER, now));
        assert_eq!(up(&turn), "a.jpg");
        assert!(!turn.go(&list, IN_ORDER, now + HOUR - 1));
        assert_eq!(turn.left_ms(Every::Hour, now + HOUR - 1), Some(1));
        for expected in ["b.jpg", "c.jpg", "a.jpg"] {
            now += HOUR;
            assert!(turn.go(&list, IN_ORDER, now));
            assert_eq!(up(&turn), expected);
        }
    }

    /// The PC was off for a week: one step, not 168.
    #[test]
    fn a_long_wait_is_one_step() {
        let list = names(&["a.jpg", "b.jpg", "c.jpg"]);
        let mut turn = Turn::default();
        turn.go(&list, IN_ORDER, HOUR);
        turn.go(&list, IN_ORDER, 169 * HOUR);
        assert_eq!(up(&turn), "b.jpg");
        assert_eq!(turn.left_ms(Every::Hour, 169 * HOUR), Some(HOUR));
    }

    #[test]
    fn never_means_never() {
        let list = names(&["a.jpg", "b.jpg"]);
        let never = Turning {
            every: Every::Never,
            shuffle: false,
        };
        let mut turn = Turn::default();
        assert!(turn.go(&list, never, 0));
        assert!(!turn.go(&list, never, u64::MAX));
        assert_eq!(turn.left_ms(Every::Never, u64::MAX), None);
    }

    #[test]
    fn a_picture_that_is_gone_makes_way_for_the_next() {
        let mut turn = Turn {
            picture: Some("b.jpg".into()),
            ..Turn::default()
        };
        assert!(turn.go(&names(&["a.jpg", "c.jpg"]), IN_ORDER, 1));
        assert_eq!(up(&turn), "c.jpg");
        assert!(turn.go(&[], IN_ORDER, 2));
        assert_eq!(turn.picture, None);
        // One comes back.
        assert!(turn.go(&names(&["d.jpg"]), IN_ORDER, 3));
        assert_eq!(up(&turn), "d.jpg");
    }

    #[test]
    fn a_clock_set_back_does_not_hold_a_picture() {
        let list = names(&["a.jpg", "b.jpg"]);
        let mut turn = Turn::default();
        turn.go(&list, IN_ORDER, 1_000 * HOUR);
        assert!(!turn.go(&list, IN_ORDER, HOUR));
        assert!(turn.go(&list, IN_ORDER, 2 * HOUR));
        assert_eq!(up(&turn), "b.jpg");
    }

    #[test]
    fn shuffled_shows_each_once_a_round() {
        let list: Vec<String> = (0..20).map(|n| format!("{n}.jpg")).collect();
        let mut turn = Turn::default();
        let mut now = 0;
        let mut all = Vec::new();
        let mut before = String::new();
        for _ in 0..5 {
            let mut round = Vec::new();
            for _ in 0..list.len() {
                now += HOUR;
                assert!(turn.go(&list, SHUFFLED, now));
                assert_ne!(up(&turn), before, "the same one twice in a row");
                before = up(&turn).to_owned();
                round.push(before.clone());
            }
            all.push(round);
        }
        let mut first = all[0].clone();
        first.sort_by(|a, b| natural(a, b));
        assert_eq!(first, list, "each once");
        assert_ne!(all[0], list, "not the folder's order");
        assert_ne!(all[0], all[1], "another order each round");
    }

    #[test]
    fn one_picture_stays() {
        let list = names(&["a.jpg"]);
        for how in [IN_ORDER, SHUFFLED] {
            let mut turn = Turn::default();
            assert!(turn.go(&list, how, 0));
            assert!(!turn.go(&list, how, HOUR));
            assert_eq!(up(&turn), "a.jpg");
        }
    }
}
