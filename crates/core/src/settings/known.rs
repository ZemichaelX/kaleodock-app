//! Reading a settings file piece by piece. Every field this version knows is
//! used, whatever version wrote the file. What it can't read costs only
//! itself: a missing field and an unreadable value get their default, and an
//! unknown field and an unreadable list entry (one pin, one widget) stay in
//! the file, unused ([`Rest`]). So one field never costs the pins or the
//! widgets (KD-048, KD-077, KD-078).
//!
//! The settings' structs have `deny_unknown_fields`: that is how an unknown
//! field is found here. One without it would lose such a field without a
//! word at the next save.

use std::fmt::Write as _;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use serde_path_to_error::Segment;

use crate::scenes::SceneId;

/// More than this many pieces left out and the file isn't worth reading.
const MOST_LEFT_OUT: usize = 4096;

/// What [`read`] made of a document.
#[derive(Debug, Clone)]
pub struct Known<T> {
    pub value: T,
    /// What the document has besides, for the next save.
    pub rest: Rest,
    /// Fields it doesn't have, by their path: they have their default.
    pub missing: Vec<String>,
    /// Fields this version doesn't know, by their path.
    pub unknown: Vec<String>,
    /// Values this version can't read, by their path.
    pub unread: Vec<String>,
    /// The highest number of a widget in what was left out.
    pub unseen: Option<u32>,
    /// Widgets may be gone from `value` without their numbers being known.
    pub lost: bool,
    /// A value was given up for its default, so the document has more than
    /// `value` and [`Rest`] together.
    pub given_up: bool,
}

/// What a file has that this version doesn't use, and where it goes.
#[derive(Debug, Clone, Default)]
pub struct Rest(Vec<Piece>);

#[derive(Debug, Clone)]
struct Piece {
    path: Vec<Step>,
    what: What,
}

#[derive(Debug, Clone, PartialEq)]
enum Step {
    Key(String),
    /// While reading: an entry's place in its list.
    Index(usize),
    /// Afterwards the entry itself, by its number if it has one: the user
    /// may move it, or change its list.
    Numbered(Value),
    Same(Value),
}

#[derive(Debug, Clone)]
enum What {
    /// An unknown field.
    Field(String, Value),
    /// A list entry that can't be read, with its place.
    Entry(usize, Value),
    /// A value that can't be read and was given up. Not put back: only kept
    /// until all is read, for an entry it was in that can't be read at all.
    GivenUp(String, Value),
}

/// Reads what this version knows of `doc`. `None` when that is nothing.
pub fn read<T: DeserializeOwned + Serialize + Default>(mut doc: Value) -> Option<Known<T>> {
    let mut reader = Reader {
        defaults: serde_json::to_value(T::default()).ok()?,
        rest: Vec::new(),
        missing: Vec::new(),
        unknown: Vec::new(),
        unread: Vec::new(),
        unseen: None,
        lost: false,
    };
    for _ in 0..=MOST_LEFT_OUT {
        let Some((path, message)) = failure::<T>(&doc) else {
            return reader.done::<T>(serde_json::from_value(doc).ok()?);
        };
        if !reader.leave_out(&mut doc, path, &message) {
            return None;
        }
    }
    None
}

struct Reader {
    defaults: Value,
    rest: Vec<Piece>,
    missing: Vec<String>,
    unknown: Vec<String>,
    unread: Vec<String>,
    unseen: Option<u32>,
    lost: bool,
}

impl Reader {
    fn done<T: Serialize>(mut self, value: T) -> Option<Known<T>> {
        let read = serde_json::to_value(&value).ok()?;
        let read_whole = self.rest.len();
        self.rest
            .retain(|piece| !matches!(piece.what, What::GivenUp(..)));
        let given_up = self.rest.len() < read_whole;
        for piece in &mut self.rest {
            by_entry(&read, &mut piece.path);
        }
        Some(Known {
            value,
            rest: Rest(self.rest),
            missing: self.missing,
            unknown: self.unknown,
            unread: self.unread,
            unseen: self.unseen,
            lost: self.lost,
            given_up,
        })
    }

    /// Makes the smallest change that gets past one error. False when there
    /// is none, so the caller stops.
    fn leave_out(&mut self, doc: &mut Value, mut path: Vec<Step>, message: &str) -> bool {
        if let Some(name) = quoted(message, "unknown field `") {
            // The path ends at the object that has the field, or at the field.
            if path.last() == Some(&Step::Key(name.to_owned())) {
                path.pop();
            }
            if let Some(Value::Object(map)) = at(doc, &path)
                && let Some(value) = map.remove(name)
            {
                self.unknown.push(named(&path, name));
                self.look_for_widgets(&value);
                self.rest.push(Piece {
                    path,
                    what: What::Field(name.to_owned(), value),
                });
                return true;
            }
        }
        if let Some(name) = quoted(message, "missing field `")
            && matches!(at(doc, &path), Some(Value::Object(map)) if !map.contains_key(name))
        {
            path.push(Step::Key(name.to_owned()));
            if let Some(default) = self.default_at(&path)
                && put(doc, &path, default)
            {
                self.lost |= holds_widgets(&path);
                self.missing.push(written(&path));
                return true;
            }
            path.pop();
            // What holds it can't be read without it.
            return self.drop_out(doc, &path);
        }
        if let Some(name) = quoted(message, "unknown variant `")
            && let Some((Step::Key(key), holder)) = path.split_last()
            && key == name
            && let Some(Value::Object(map)) = at(doc, holder)
            && let Some(value) = map.remove(name)
        {
            // An entry of a map whose name this version doesn't know.
            path.pop();
            self.unknown.push(named(&path, name));
            self.look_for_widgets(&value);
            self.rest.push(Piece {
                path,
                what: What::Field(name.to_owned(), value),
            });
            return true;
        }
        if let Some(default) = self.default_at(&path)
            && let Some(Step::Key(name)) = path.last().cloned()
            && let Some(slot) = at(doc, &path)
            && *slot != default
        {
            let mut was = std::mem::replace(slot, default);
            self.whole_again(&path, &mut was);
            self.look_for_widgets(&was);
            self.lost |= holds_widgets(&path);
            self.unread.push(written(&path));
            path.pop();
            self.rest.push(Piece {
                path,
                what: What::GivenUp(name, was),
            });
            return true;
        }
        self.drop_out(doc, &path)
    }

    /// Takes the value at `path` out of the list or the object it is in.
    fn drop_out(&mut self, doc: &mut Value, path: &[Step]) -> bool {
        let Some((last, parent)) = path.split_last() else {
            return false;
        };
        let taken = match (at(doc, parent), last) {
            (Some(Value::Array(entries)), Step::Index(index)) if *index < entries.len() => {
                Some(entries.remove(*index))
            }
            (Some(Value::Object(map)), Step::Key(key)) => map.remove(key),
            _ => None,
        };
        let Some(mut value) = taken else {
            return false;
        };
        self.whole_again(path, &mut value);
        self.look_for_widgets(&value);
        self.unread.push(written(path));
        let what = match last {
            Step::Index(index) => {
                self.move_up(parent, *index);
                if holds_widgets(parent) && value.is_object() {
                    // One without a number is still one that isn't seen.
                    self.unseen = self.unseen.max(Some(1));
                }
                // Anything else in a list of ours was never an entry.
                self.lost |= holds_widgets(parent) && !value.is_object();
                value.is_object().then_some(What::Entry(*index, value))
            }
            Step::Key(key) => {
                self.lost |= holds_widgets(path);
                Some(What::GivenUp(key.clone(), value))
            }
            Step::Numbered(_) | Step::Same(_) => None,
        };
        self.rest.extend(what.map(|what| Piece {
            path: parent.to_vec(),
            what,
        }));
        true
    }

    /// `value`, just taken from `path`, gets back what was left out of it.
    fn whole_again(&mut self, path: &[Step], value: &mut Value) {
        let (inside, others) = std::mem::take(&mut self.rest)
            .into_iter()
            .partition(|piece| piece.path.starts_with(path));
        self.rest = others;
        let inside: Vec<Piece> = inside;
        for mut piece in inside.into_iter().rev() {
            // It is named once, by what goes in the end.
            let (names, name) = match &piece.what {
                What::Field(name, _) => (&mut self.unknown, name),
                What::GivenUp(name, _) => (&mut self.unread, name),
                What::Entry(..) => continue,
            };
            let name = named(&piece.path, name);
            if let Some(at) = names.iter().rposition(|other| *other == name) {
                names.remove(at);
            }
            piece.path.drain(..path.len());
            piece.put_back(value);
        }
    }

    /// The entry at `gone` left its list: those after it move up.
    fn move_up(&mut self, list: &[Step], gone: usize) {
        for piece in &mut self.rest {
            if piece.path.starts_with(list)
                && let Some(Step::Index(index)) = piece.path.get_mut(list.len())
                && *index > gone
            {
                *index -= 1;
            }
        }
    }

    fn look_for_widgets(&mut self, value: &Value) {
        self.unseen = self.unseen.max(highest_widget(value));
    }

    /// This version's default for the field at `path`, if it has one. The
    /// parts a list entry or a Scene must have aren't in the settings'
    /// defaults, so they are here.
    fn default_at(&self, path: &[Step]) -> Option<Value> {
        if let Some(default) = at_ref(&self.defaults, path) {
            return Some(default.clone());
        }
        let (last, parent) = path.split_last()?;
        let Step::Key(name) = last else {
            return None;
        };
        let in_widgets = matches!(parent, [.., Step::Key(of), Step::Index(_)] if of == "items");
        match name.as_str() {
            "size" if in_widgets => Some(json!("M")),
            "x" | "y" if in_widgets => Some(json!(24)),
            "items" | "pinned" => Some(json!([])),
            "widgets" => Some(json!({ "items": [] })),
            // A Scene's, by which one it is.
            "quiet" => {
                let Step::Key(scene) = parent.last()? else {
                    return None;
                };
                let scene: SceneId = serde_json::from_value(json!(scene)).ok()?;
                Some(json!(scene.starts_quiet()))
            }
            _ => None,
        }
    }
}

impl Rest {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Puts everything back in `doc`, the settings as they are now. What was
    /// in an entry the user has removed since goes with it.
    pub fn put_back(&self, doc: &mut Value) {
        // Where each goes, before any of them changes an entry.
        let fields: Vec<_> = self
            .0
            .iter()
            .filter(|piece| matches!(piece.what, What::Field(..)))
            .filter_map(|piece| Some((place(doc, &piece.path)?, piece)))
            .collect();
        for (path, piece) in fields {
            piece.put_at(doc, &path);
        }
        // The last one taken out goes back first: each has the place it had
        // then.
        for piece in self.0.iter().rev() {
            if matches!(piece.what, What::Entry(..))
                && let Some(path) = place(doc, &piece.path)
            {
                piece.put_at(doc, &path);
            }
        }
    }
}

impl Piece {
    fn put_back(&self, doc: &mut Value) {
        self.put_at(doc, &self.path);
    }

    fn put_at(&self, doc: &mut Value, path: &[Step]) {
        match (at(doc, path), &self.what) {
            (Some(Value::Object(map)), What::Field(name, value)) => {
                map.entry(name.as_str()).or_insert_with(|| value.clone());
            }
            (Some(Value::Object(map)), What::GivenUp(name, value)) => {
                map.insert(name.clone(), value.clone());
            }
            (Some(Value::Array(list)), What::Entry(index, value)) => {
                list.insert((*index).min(list.len()), value.clone());
            }
            _ => {}
        }
    }
}

/// `path` with the place each entry has in `doc` now. `None` when one is
/// gone.
fn place(doc: &Value, path: &[Step]) -> Option<Vec<Step>> {
    let mut here = doc;
    let mut found = Vec::with_capacity(path.len());
    for step in path {
        let index = match step {
            Step::Key(key) => {
                here = here.get(key.as_str())?;
                found.push(step.clone());
                continue;
            }
            Step::Index(index) => *index,
            Step::Numbered(id) => here
                .as_array()?
                .iter()
                .position(|entry| entry.get("id") == Some(id))?,
            Step::Same(same) => here.as_array()?.iter().position(|entry| entry == same)?,
        };
        here = here.get(index)?;
        found.push(Step::Index(index));
    }
    Some(found)
}

/// The highest number of a widget anywhere in `value`: an `id`, or the
/// `above` a list of widgets keeps.
#[must_use]
pub fn highest_widget(value: &Value) -> Option<u32> {
    match value {
        Value::Array(list) => list.iter().filter_map(highest_widget).max(),
        Value::Object(map) => ["id", "above"]
            .iter()
            .filter_map(|key| map.get(*key).and_then(as_number))
            .chain(map.values().filter_map(highest_widget))
            .max(),
        _ => None,
    }
}

fn as_number(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|id| u32::try_from(id).ok())
}

/// Whether `path` is a list of widgets, or what holds one.
fn holds_widgets(path: &[Step]) -> bool {
    matches!(path.last(), Some(Step::Key(key)) if key == "widgets" || key == "items" || key == "takenOut")
}

fn quoted<'a>(message: &'a str, before: &str) -> Option<&'a str> {
    let rest = &message[message.find(before)? + before.len()..];
    rest.split('`').next()
}

/// Where reading `doc` as `T` fails, as far as that is in `doc`, and why.
/// `None` when it doesn't.
fn failure<T: DeserializeOwned>(doc: &Value) -> Option<(Vec<Step>, String)> {
    let err = serde_path_to_error::deserialize::<_, T>(doc).err()?;
    let whole = err.to_string();
    let mut found = Vec::new();
    let mut here = doc;
    for segment in err.path() {
        let step = match segment {
            Segment::Seq { index } => Step::Index(*index),
            Segment::Map { key } | Segment::Enum { variant: key } => Step::Key(key.clone()),
            // The names of a map such as the Scenes' aren't told.
            Segment::Unknown => match failing_key::<T>(doc, &found, here, &whole) {
                Some(key) => Step::Key(key),
                None => break,
            },
        };
        let next = match &step {
            Step::Key(key) => here.get(key.as_str()),
            Step::Index(index) => here.get(*index),
            Step::Numbered(_) | Step::Same(_) => None,
        };
        let Some(next) = next else { break };
        found.push(step);
        here = next;
    }
    Some((found, err.into_inner().to_string()))
}

/// The entry of `map`, at `path` in `doc`, that reading fails at: with it
/// alone there, it still fails in the same way, the place included.
fn failing_key<T: DeserializeOwned>(
    doc: &Value,
    path: &[Step],
    map: &Value,
    failed: &str,
) -> Option<String> {
    map.as_object()?.iter().find_map(|(key, value)| {
        let mut alone = doc.clone();
        *at(&mut alone, path)? = json!({ key: value });
        let err = serde_path_to_error::deserialize::<_, T>(&alone).err()?;
        (err.to_string() == failed).then(|| key.clone())
    })
}

/// `path` with each list's entry in place of its index: the one `doc` has
/// there.
fn by_entry(doc: &Value, path: &mut [Step]) {
    let mut here = Some(doc);
    for step in path {
        here = match step {
            Step::Key(key) => here.and_then(|value| value.get(key.as_str())),
            Step::Index(index) => {
                let entry = here.and_then(|value| value.get(*index));
                if let Some(entry) = entry {
                    *step = match entry.get("id") {
                        Some(id) => Step::Numbered(id.clone()),
                        None => Step::Same(entry.clone()),
                    };
                }
                entry
            }
            Step::Numbered(_) | Step::Same(_) => None,
        };
    }
}

fn at<'a>(mut value: &'a mut Value, path: &[Step]) -> Option<&'a mut Value> {
    for step in path {
        value = match step {
            Step::Key(key) => value.get_mut(key.as_str())?,
            Step::Index(index) => value.get_mut(*index)?,
            Step::Numbered(_) | Step::Same(_) => return None,
        };
    }
    Some(value)
}

fn at_ref<'a>(mut value: &'a Value, path: &[Step]) -> Option<&'a Value> {
    for step in path {
        value = match step {
            Step::Key(key) => value.get(key.as_str())?,
            // The defaults of a list are whole: none of its entries' own.
            _ => return None,
        };
    }
    Some(value)
}

/// Puts `value` in the object that `path` goes through last.
fn put(doc: &mut Value, path: &[Step], value: Value) -> bool {
    let Some((Step::Key(key), parent)) = path.split_last() else {
        return false;
    };
    let Some(Value::Object(map)) = at(doc, parent) else {
        return false;
    };
    let map: &mut Map<String, Value> = map;
    map.insert(key.clone(), value);
    true
}

fn named(path: &[Step], name: &str) -> String {
    let mut whole = written(path);
    if !whole.is_empty() {
        whole.push('.');
    }
    whole.push_str(name);
    whole
}

/// `path` for the log: "apps.pinned[1].launch". Names and places, no values.
fn written(path: &[Step]) -> String {
    let mut text = String::new();
    for step in path {
        match step {
            Step::Key(key) => {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(key);
            }
            Step::Index(index) => {
                let _ = write!(text, "[{index}]");
            }
            Step::Numbered(_) | Step::Same(_) => text.push_str("[]"),
        }
    }
    text
}

#[cfg(test)]
mod tests;
