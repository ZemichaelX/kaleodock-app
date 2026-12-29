//! The files the user pinned: one list for every Pinned files widget, in
//! `pins.json` on this PC. It holds where they are, never a copy, and stays
//! when a widget is removed, as to-dos do.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};

use crate::local::kept::{self, Content, Kept};

/// More would be a folder of its own.
pub const MOST: usize = 24;

/// How often the list changed since the start.
static CHANGES: AtomicI64 = AtomicI64::new(0);
static PINS: Kept<Pins> = Kept::new();

#[derive(Debug, Default)]
struct Pins(Vec<PathBuf>);

impl Content for Pins {
    const FILE: &'static str = "pins.json";

    fn read(bytes: &[u8]) -> Option<Self> {
        kept::list(bytes).map(Self)
    }

    fn write(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&self.0)
    }
}

/// The list, read the first time somebody asks. Waits for a file another
/// program holds: not on the dock's thread.
fn pins() -> &'static Kept<Pins> {
    PINS.want(true, || {});
    &PINS
}

pub fn all() -> Vec<PathBuf> {
    pins().read(|pins| pins.0.clone()).unwrap_or_default()
}

/// Whether the widget has to say that its list can't be read.
pub fn unread() -> bool {
    pins().unread()
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// `list` with `new` at its end, without those it has.
fn joined(mut list: Vec<PathBuf>, new: Vec<PathBuf>) -> Vec<PathBuf> {
    for path in new {
        if list.len() < MOST && path.is_absolute() && !list.iter().any(|one| same(one, &path)) {
            list.push(path);
        }
    }
    list
}

fn change(pins: &'static Kept<Pins>, change: impl FnOnce(Vec<PathBuf>) -> Vec<PathBuf>) {
    // Not before the user's list is there.
    pins.unread();
    let changed = pins.change(|pins| {
        let before = pins.0.clone();
        pins.0 = change(std::mem::take(&mut pins.0));
        pins.0 != before
    });
    if changed {
        CHANGES.fetch_add(1, Ordering::Release);
    }
}

pub fn changes() -> i64 {
    CHANGES.load(Ordering::Acquire)
}

pub fn add(new: Vec<PathBuf>) {
    change(pins(), |list| joined(list, new));
}

pub fn remove(path: &Path) {
    change(pins(), |mut list| {
        list.retain(|one| !same(one, path));
        list
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::kept::testing;

    #[test]
    fn a_file_is_pinned_once_and_the_list_ends() {
        let path = |name: &str| std::env::temp_dir().join(name);
        let list = joined(
            vec![path("a.txt")],
            vec![path("A.TXT"), path("b.txt"), "c".into()],
        );
        assert_eq!(list, [path("a.txt"), path("b.txt")]);
        let many = (0..40).map(|n| path(&n.to_string())).collect();
        assert_eq!(joined(Vec::new(), many).len(), MOST);
    }

    #[test]
    fn an_unknown_value_costs_only_itself() {
        let pins = |text: &str| Pins::read(text.as_bytes()).map(|pins| pins.0);
        assert_eq!(
            pins(r#"["C:\\a.txt", 5, {"path": "C:\\b.txt"}, "C:\\c.txt"]"#),
            Some(vec!["C:\\a.txt".into(), "C:\\c.txt".into()])
        );
    }

    #[test]
    fn a_held_or_damaged_list_is_never_written_over() {
        let old = std::env::temp_dir().join("old.txt");
        let new = std::env::temp_dir().join("new.txt");
        let bytes = serde_json::to_vec(&[old]).unwrap_or_default();
        testing::held_and_damaged::<Pins>(&bytes, |pins| {
            change(pins, |list| joined(list, vec![new.clone()]));
        });
    }
}
