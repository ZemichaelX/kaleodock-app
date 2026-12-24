//! `alarms.json`: the alarms to come and the ones missed. Its rule is the
//! settings': one another program holds is left alone, and one that is
//! damaged costs only what can't be read (KD-127). An entry that is whole
//! still rings, a value that isn't costs itself, and the file as it was
//! stays beside the new one.

use std::io;
use std::path::Path;

use kaleo_core::patient;
use serde_json::{Map, Value};

use super::{Due, Kept};

/// How much of the file this version understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Read {
    Whole,
    /// It has fields a newer version added. Nothing is wrong with it, but
    /// the next write would lose them.
    More,
    /// It was cut short, or something in it can't be read.
    Damaged,
}

/// What is kept in the file, nothing without one. An error if it is there
/// but another program holds it.
pub fn read(path: &Path) -> io::Result<(Kept, Read)> {
    match patient::read_at_start(path) {
        Ok(bytes) => Ok(understand(&bytes)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok((Kept::default(), Read::Whole)),
        Err(err) => Err(err),
    }
}

/// Whole or not at all, and on the disk: a PC that goes off half-way leaves
/// the old one.
pub fn write(path: &Path, kept: &Kept) -> io::Result<()> {
    if kept.coming.is_empty() && kept.missed.is_empty() {
        return match std::fs::remove_file(path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        };
    }
    taskbar_guard::atomic::write(path, &serde_json::to_vec(kept)?)
}

/// An empty file is a damaged one: the last alarm takes the file with it.
fn understand(bytes: &[u8]) -> (Kept, Read) {
    let mut read = Read::Whole;
    let kept = if let Ok(Value::Object(mut file)) = serde_json::from_slice(bytes) {
        let mut list = |name| {
            if let Some(Value::Array(list)) = file.remove(name) {
                dues(list, &mut read)
            } else {
                read = Read::Damaged;
                Vec::new()
            }
        };
        let kept = Kept {
            coming: list("coming"),
            missed: list("missed"),
        };
        more(&file, &mut read);
        kept
    } else {
        read = Read::Damaged;
        // A cut may go through a letter.
        let text = String::from_utf8_lossy(bytes);
        Kept {
            coming: dues(before_the_cut(&text, "coming"), &mut read),
            missed: dues(before_the_cut(&text, "missed"), &mut read),
        }
    };
    (kept, read)
}

fn more(left: &Map<String, Value>, read: &mut Read) {
    if !left.is_empty() {
        *read = (*read).max(Read::More);
    }
}

fn dues(list: Vec<Value>, read: &mut Read) -> Vec<Due> {
    list.into_iter()
        .filter_map(|value| {
            let due = due(value, read);
            if due.is_none() {
                *read = Read::Damaged;
            }
            due
        })
        .collect()
}

/// An alarm needs its time and whose it is. Without a name it still rings.
fn due(value: Value, read: &mut Read) -> Option<Due> {
    let Value::Object(mut value) = value else {
        return None;
    };
    let at = value.remove("at")?.as_i64()?;
    let mut number = |name| u32::try_from(value.remove(name)?.as_u64()?).ok();
    let (widget, id) = (number("widget")?, number("id")?);
    let name = if let Some(Value::String(name)) = value.remove("name") {
        name
    } else {
        *read = Read::Damaged;
        String::new()
    };
    // One an older version kept has none.
    let wall = value.remove("wall").and_then(|wall| wall.as_i64());
    more(&value, read);
    Some(Due {
        at,
        widget,
        id,
        name,
        wall,
    })
}

/// The whole entries of the list `name` in a file that ends too early, or
/// has something else in it after them.
fn before_the_cut(text: &str, name: &str) -> Vec<Value> {
    let mut whole = Vec::new();
    // As it is written: without spaces, and a quote in a name has a
    // backslash before it, so no name looks like this.
    let Some((_, mut rest)) = text.split_once(&format!("\"{name}\":[")) else {
        return whole;
    };
    loop {
        let mut values = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
        let Some(Ok(value)) = values.next() else {
            return whole;
        };
        let read = values.byte_offset();
        whole.push(value);
        match rest.get(read..).and_then(|rest| rest.strip_prefix(',')) {
            Some(next) => rest = next,
            None => return whole,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a failed test may panic")]
mod tests {
    use super::*;

    fn due(at: i64, widget: u32, name: &str) -> Due {
        Due {
            at,
            widget,
            id: 1,
            name: name.to_owned(),
            wall: None,
        }
    }

    fn kept() -> Kept {
        let by_the_clock = Due {
            wall: Some(3_605_000),
            ..due(5_000, 1, "Tåg \"missed\":[")
        };
        Kept {
            coming: vec![by_the_clock, due(6_000, 2, "Two")],
            missed: vec![due(1_000, 3, "Three")],
        }
    }

    #[test]
    fn a_file_that_ends_anywhere_has_the_alarms_before_the_end() {
        let whole = serde_json::to_vec(&kept()).unwrap();
        assert_eq!(understand(&whole), (kept(), Read::Whole));
        let mut had = 0;
        for end in 0..whole.len() {
            // Nothing after the end, or the zeros a power cut leaves.
            for zeros in [0, 512] {
                let mut bytes = whole[..end].to_vec();
                bytes.resize(end + zeros, 0);
                let (some, read) = understand(&bytes);
                assert_eq!(read, Read::Damaged, "cut at {end}");
                assert!(kept().coming.starts_with(&some.coming), "cut at {end}");
                assert!(kept().missed.starts_with(&some.missed), "cut at {end}");
                let has = some.coming.len() + some.missed.len();
                assert!(has >= had, "cut at {end}");
                had = has;
            }
        }
        assert_eq!(had, 3, "only the last brackets were gone");
    }

    #[test]
    fn a_value_that_cannot_be_read_costs_only_itself() {
        let with = |entry: &str| {
            let file = format!(
                r#"{{"coming":[{entry},{{"at":6000,"widget":2,"id":1,"name":"Two"}}],"missed":[]}}"#
            );
            let (kept, read) = understand(file.as_bytes());
            assert_eq!(kept.coming.last(), Some(&due(6_000, 2, "Two")), "{entry}");
            (kept.coming.len(), read)
        };
        // Without a time, or a widget to be on, there is nothing to ring.
        for entry in [
            "7",
            "null",
            "{}",
            r#"{"at":"soon","widget":1,"id":1,"name":"One"}"#,
            r#"{"at":5000,"widget":-1,"id":1,"name":"One"}"#,
            r#"{"at":5000,"widget":1,"name":"One"}"#,
        ] {
            assert_eq!(with(entry), (1, Read::Damaged), "{entry}");
        }
        // Without its name an alarm still rings.
        for entry in [
            r#"{"at":5000,"widget":1,"id":1}"#,
            r#"{"at":5000,"widget":1,"id":1,"name":4}"#,
        ] {
            assert_eq!(with(entry), (2, Read::Damaged), "{entry}");
        }
        // One list that is none leaves the other.
        let (kept, read) =
            understand(br#"{"coming":7,"missed":[{"at":1000,"widget":3,"id":1,"name":"Three"}]}"#);
        assert_eq!((kept.coming.len(), kept.missed.len()), (0, 1));
        assert_eq!(read, Read::Damaged);
    }

    #[test]
    fn an_alarm_an_older_version_kept_is_whole() {
        let old = br#"{"coming":[{"at":5000,"widget":1,"id":1,"name":"One"}],"missed":[]}"#;
        let (kept, read) = understand(old);
        assert_eq!((kept.coming[0].wall, read), (None, Read::Whole));
    }

    #[test]
    fn a_newer_versions_field_is_no_damage() {
        let due = r#"{"at":5000,"widget":1,"id":1,"name":"One","sound":"Bells"}"#;
        for file in [
            format!(r#"{{"coming":[{due}],"missed":[]}}"#),
            r#"{"coming":[],"missed":[],"version":2}"#.to_owned(),
        ] {
            assert_eq!(understand(file.as_bytes()).1, Read::More);
        }
        let both = format!(r#"{{"coming":[{due},7],"missed":[]}}"#);
        assert_eq!(understand(both.as_bytes()).1, Read::Damaged);
    }
}
