//! The files the user pinned: one list for every Pinned files widget, in
//! `pins.json` on this PC. It holds where they are, never a copy, and stays
//! when a widget is removed, as to-dos do.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use tracing::warn;

/// More would be a folder of its own.
pub const MOST: usize = 24;

/// How often the list changed since the start.
static CHANGES: AtomicI64 = AtomicI64::new(0);
static PINS: Mutex<Option<Vec<PathBuf>>> = Mutex::new(None);

fn file() -> PathBuf {
    taskbar_guard::paths::data_dir().join("pins.json")
}

fn pins() -> MutexGuard<'static, Option<Vec<PathBuf>>> {
    let mut pins = PINS.lock().unwrap_or_else(PoisonError::into_inner);
    if pins.is_none() {
        let saved = std::fs::read(file())
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok());
        *pins = Some(saved.unwrap_or_default());
    }
    pins
}

pub fn all() -> Vec<PathBuf> {
    pins().clone().unwrap_or_default()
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

fn change(change: impl FnOnce(Vec<PathBuf>) -> Vec<PathBuf>) {
    let mut pins = pins();
    let list = change(pins.take().unwrap_or_default());
    // Beside the file and then in its place: a crash leaves the old one.
    let beside = file().with_extension("json.new");
    let saved = serde_json::to_vec(&list)
        .map_err(std::io::Error::other)
        .and_then(|text| std::fs::write(&beside, text))
        .and_then(|()| std::fs::rename(&beside, file()));
    if let Err(err) = saved {
        warn!(%err, "pinned files: not saved");
    }
    *pins = Some(list);
    CHANGES.fetch_add(1, Ordering::Release);
}

pub fn changes() -> i64 {
    CHANGES.load(Ordering::Acquire)
}

pub fn add(new: Vec<PathBuf>) {
    change(|list| joined(list, new));
}

pub fn remove(path: &Path) {
    change(|mut list| {
        list.retain(|one| !same(one, path));
        list
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
