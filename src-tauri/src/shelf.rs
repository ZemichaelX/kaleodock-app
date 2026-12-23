//! The File shelf at run time (docs/file-shelf.md): the one shelf, its
//! small file on this PC, and what the disk says about each link. The
//! rules are `kaleo_core::shelf`.
//!
//! The shelf keeps links, never copies. A file is never opened or read:
//! only its size and whether it is still there. The links are kept in
//! `%LOCALAPPDATA%\KaleoDock\shelf.json` until cleared, never sent
//! anywhere, and never written to the log: the log only counts.

#![allow(
    dead_code,
    reason = "called by the shelf's commands, which the lead adds (docs/file-shelf.md)"
)]

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use kaleo_core::shelf::{Found, Shelf, ShelfView, view as shelf_view};
use tauri::AppHandle;
use tracing::{info, warn};

struct Run {
    app: AppHandle,
    /// How the pages hear that the shelf changed.
    tell: fn(&AppHandle),
    file: PathBuf,
    shelf: Shelf,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

/// The state, even after a panic elsewhere left the lock poisoned: the
/// links are still good.
fn run() -> MutexGuard<'static, Option<Run>> {
    RUN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Loads the shelf from its file (a missing or damaged one is an empty
/// shelf). `tell` is how the pages hear of a change. Called once at
/// start-up.
pub fn start(app: &AppHandle, tell: fn(&AppHandle)) {
    let file = taskbar_guard::paths::data_dir().join("shelf.json");
    let shelf = std::fs::read_to_string(&file)
        .map(|text| Shelf::from_json(&text))
        .unwrap_or_default();
    info!(files = shelf.entries().len(), "shelf: loaded");
    *run() = Some(Run {
        app: app.clone(),
        tell,
        file,
        shelf,
    });
}

/// Writes the shelf beside its file and swaps it in, so a crash mid-way
/// leaves the old file whole.
fn save(run: &Run) {
    let beside = run.file.with_extension("json.new");
    let written = std::fs::write(&beside, run.shelf.to_json())
        .and_then(|()| std::fs::rename(&beside, &run.file));
    if let Err(err) = written {
        warn!(%err, "shelf: not saved; it is kept until the dock quits");
    }
}

/// Changes the shelf, saves it if `change` says it changed, and tells the
/// pages.
fn change(change: impl FnOnce(&mut Shelf) -> bool) {
    let told = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        if !change(&mut run.shelf) {
            return;
        }
        save(run);
        (run.app.clone(), run.tell)
    };
    (told.1)(&told.0);
}

/// What the disk holds at `path`: a file's size, a folder, or nothing.
fn find(path: &str) -> Option<Found> {
    let meta = std::fs::metadata(path).ok()?;
    Some(if meta.is_dir() {
        Found::Folder
    } else {
        Found::File(meta.len())
    })
}

/// The shelf as it is drawn, with what the disk says now. Call it off the
/// UI thread: a link to a drive that sleeps or a share that is away can
/// take a moment to answer.
pub fn view() -> ShelfView {
    let shelf = run()
        .as_ref()
        .map(|run| run.shelf.clone())
        .unwrap_or_default();
    shelf_view(&shelf, find)
}

/// Files were dropped on the shelf's tile. Returns how many are new.
pub fn add(paths: &[String]) -> usize {
    let mut new = 0;
    change(|shelf| {
        let before = shelf.entries().to_vec();
        new = shelf.add(paths.iter().map(String::as_str), now_ms());
        shelf.entries() != before.as_slice()
    });
    info!(dropped = paths.len(), new, "shelf: files parked");
    new
}

/// Takes one link off the shelf. The file itself is never touched.
pub fn remove(path: &str) {
    change(|shelf| shelf.remove(path));
}

/// Clear all.
pub fn clear() {
    change(|shelf| {
        let had = !shelf.entries().is_empty();
        shelf.clear();
        had
    });
}

/// The file to carry when a row is dragged out: `path` only if it is on
/// the shelf and still there. A page can never make the dock hand out a
/// file that was not parked.
pub fn drag_path(path: &str) -> Option<PathBuf> {
    let held = run().as_ref().is_some_and(|run| run.shelf.holds(path));
    (held && find(path).is_some()).then(|| PathBuf::from(path))
}
