//! Reading a settings file from a newer Kaleo Dock. Every field this version
//! knows is kept; only what it can't read is left out, one piece at a time,
//! so one unknown field never costs the pins or the widgets.

use serde_json::Value;
use serde_path_to_error::Segment;

use super::{SETTINGS_VERSION, Settings};

/// More than this many pieces left out and the file isn't worth reading.
const MOST_LEFT_OUT: usize = 256;

/// What [`read_known`] made of a newer file.
#[derive(Debug)]
pub struct Known {
    pub settings: Settings,
    /// How many fields, entries or values this version had to leave out.
    pub left_out: usize,
}

/// Reads what this version knows of a newer settings document. `None` when
/// it isn't a settings document at all.
pub fn read_known(mut doc: Value) -> Option<Known> {
    let template = serde_json::to_value(Settings::default()).ok()?;
    doc.as_object_mut()?
        .insert("version".into(), Value::from(SETTINGS_VERSION));
    let mut left_out = 0;
    loop {
        let err = match serde_path_to_error::deserialize::<_, Settings>(&doc) {
            Ok(settings) => return Some(Known { settings, left_out }),
            Err(err) => err,
        };
        let path: Vec<Segment> = err.path().iter().cloned().collect();
        let message = err.into_inner().to_string();
        if left_out == MOST_LEFT_OUT || !leave_out(&mut doc, &template, &path, &message) {
            return None;
        }
        left_out += 1;
    }
}

/// Makes the smallest change that gets past one error. False when nothing
/// can be changed, so the caller stops.
fn leave_out(doc: &mut Value, template: &Value, path: &[Segment], message: &str) -> bool {
    if let Some(name) = quoted(message, "unknown field `") {
        // The path ends at the object that has the field, or at the field.
        let object = match path.split_last() {
            Some((Segment::Map { key }, parent)) if key == name => parent,
            _ => path,
        };
        if let Some(Value::Object(map)) = at(doc, object)
            && map.remove(name).is_some()
        {
            return true;
        }
    }
    if let Some(name) = quoted(message, "missing field `")
        && let Some(Value::Object(defaults)) = at_ref(template, path)
        && let Some(default) = defaults.get(name)
        && let Some(Value::Object(map)) = at(doc, path)
    {
        map.insert(name.to_owned(), default.clone());
        return true;
    }
    // A value this version can't read: this version's default for it where
    // there is one, or else the entry that holds it is dropped from its list
    // or map, so one unreadable pin costs that pin and not the others.
    let known = (0..=path.len())
        .rev()
        .find(|&len| at_ref(template, &path[..len]).is_some())
        .unwrap_or(0);
    if known == path.len() {
        return replace(doc, path, template);
    }
    let (entry, parent) = (&path[known], &path[..known]);
    match (at(doc, parent), entry) {
        (Some(Value::Array(list)), Segment::Seq { index }) if *index < list.len() => {
            list.remove(*index);
            true
        }
        (Some(Value::Object(map)), Segment::Map { key } | Segment::Enum { variant: key }) => {
            map.remove(key).is_some() || replace(doc, parent, template)
        }
        _ => replace(doc, parent, template),
    }
}

/// Puts this version's default at `path`. False when it is already there.
fn replace(doc: &mut Value, path: &[Segment], template: &Value) -> bool {
    match (at(doc, path), at_ref(template, path)) {
        (Some(slot), Some(default)) if slot != default => {
            *slot = default.clone();
            true
        }
        _ => false,
    }
}

fn quoted<'a>(message: &'a str, before: &str) -> Option<&'a str> {
    let rest = &message[message.find(before)? + before.len()..];
    rest.split('`').next()
}

fn at<'a>(mut value: &'a mut Value, path: &[Segment]) -> Option<&'a mut Value> {
    for segment in path {
        value = match segment {
            Segment::Seq { index } => value.get_mut(*index)?,
            Segment::Map { key } | Segment::Enum { variant: key } => value.get_mut(key.as_str())?,
            Segment::Unknown => return None,
        };
    }
    Some(value)
}

fn at_ref<'a>(mut value: &'a Value, path: &[Segment]) -> Option<&'a Value> {
    for segment in path {
        value = match segment {
            Segment::Seq { index } => value.get(*index)?,
            Segment::Map { key } | Segment::Enum { variant: key } => value.get(key.as_str())?,
            Segment::Unknown => return None,
        };
    }
    Some(value)
}
