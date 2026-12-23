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

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use kaleo_core::shelf::{Found, Glyph, Shelf, ShelfView, view as shelf_view};
use kaleo_core::win::shelf::{Dragged, drag_out, picture, this_thread};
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
/// start-up, on the UI thread.
pub fn start(app: &AppHandle, tell: fn(&AppHandle)) {
    let file = taskbar_guard::paths::data_dir().join("shelf.json");
    let shelf = std::fs::read_to_string(&file)
        .map(|text| Shelf::from_json(&text))
        .unwrap_or_default();
    info!(files = shelf.entries().len(), "shelf: loaded");
    // Start-up runs on the UI thread: a drag out shares its input.
    let _ = UI_THREAD.set(this_thread());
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

/// The shell's small picture is read for this many images at most: the
/// faces never show more thumbnails than that at once.
const PICTURES: usize = 12;
/// The side of a picture, in pixels (twice the largest thumbnail drawn,
/// for a sharp one at 200% scale).
const PICTURE_PX: u32 = 64;

/// The shell's picture of each image in `view`, as a `data:` URL, in the
/// items' order; `None` for every other file, for a missing one, and for
/// an image the shell has no thumbnail of. Call it off the UI thread: the
/// shell may have to make a thumbnail. The pictures are not kept or
/// written anywhere.
pub fn pictures(view: &ShelfView) -> Vec<Option<String>> {
    let mut left = PICTURES;
    view.items
        .iter()
        .map(|item| {
            if left == 0 || item.missing || item.glyph != Glyph::Image {
                return None;
            }
            left -= 1;
            picture(Path::new(&item.path), PICTURE_PX)
                .map(|png| format!("data:image/png;base64,{}", crate::apps::base64(&png)))
        })
        .collect()
}

/// The UI thread's id, kept when the shelf starts there: a drag runs on a
/// thread of its own and shares that thread's input for its length.
static UI_THREAD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
/// A drag out is under way. There is one mouse: one drag at a time.
static DRAGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Says the drag is over when its thread ends, however it ends.
struct DragOver;

impl Drop for DragOver {
    fn drop(&mut self) {
        DRAGGING.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Carries a parked file out as a drag: a row was dragged. Only a file
/// that is on the shelf and still there is carried (`drag_path`), offered
/// as a copy or a link, never a move.
///
/// It returns at once. The drag runs on a thread of its own, so the UI
/// thread goes on answering for as long as the user holds the file, and
/// that thread logs how the drag ended, never which file. A drag asked
/// for while one is under way is dropped.
pub fn drag(path: &str) {
    use std::sync::atomic::Ordering;
    let Some(file) = drag_path(path) else {
        warn!("shelf: a drag was asked for a file that is not parked, or is gone");
        return;
    };
    let Some(ui_thread) = UI_THREAD.get().copied() else {
        warn!("shelf: a drag was asked for before the shelf started");
        return;
    };
    if DRAGGING.swap(true, Ordering::SeqCst) {
        tracing::debug!("shelf: a drag is under way already; this one is dropped");
        return;
    }
    let started = std::thread::Builder::new()
        .name("shelf-drag".into())
        .spawn(move || {
            let _over = DragOver;
            match drag_out(&file, ui_thread) {
                Ok(Dragged::Taken) => info!("shelf: a file was dragged out and taken"),
                Ok(Dragged::Cancelled) => info!("shelf: a drag out was let go or cancelled"),
                Ok(Dragged::NotHeld) => info!("shelf: a drag out was not begun, the button was up"),
                Err(err) => warn!(code = ?err.code(), "shelf: a file could not be dragged out"),
            }
        });
    if let Err(err) = started {
        DRAGGING.store(false, Ordering::SeqCst);
        warn!(%err, "shelf: no thread for the drag");
    }
}

/// The file to carry when a row is dragged out: `path` only if it is on
/// the shelf and still there. A page can never make the dock hand out a
/// file that was not parked.
pub fn drag_path(path: &str) -> Option<PathBuf> {
    let held = run().as_ref().is_some_and(|run| run.shelf.holds(path));
    (held && find(path).is_some()).then(|| PathBuf::from(path))
}
