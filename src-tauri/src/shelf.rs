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

use kaleo_core::kept::{Found as FileFound, KeptFile, Saved};
use kaleo_core::shelf::{Carry, Found, Glyph, Shelf, ShelfView, carry, view as shelf_view};
use kaleo_core::win::shelf::{Dragged, drag_out, picture};
use tauri::AppHandle;
use tracing::{info, warn};

struct Run {
    app: AppHandle,
    /// How the pages hear that the shelf changed.
    tell: fn(&AppHandle),
    shelf: Shelf,
    /// The shelf's file and what a save may do to it
    /// (`kaleo_core::shelf::open`). `None` while the file could not be
    /// read yet and is still being tried: what is parked meanwhile is
    /// kept in memory and joined to it.
    kept: Option<KeptFile>,
    /// The last save did not reach the disk.
    unsaved: bool,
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

/// Loads the shelf from its file. `tell` is how the pages hear of a
/// change. Called once at start-up.
///
/// Only a file that is not there is an empty shelf. One that is there
/// and can't be read just now is tried again for three seconds, off this
/// thread. Still held then, it is left alone for this run: nothing is
/// written over it and it is not renamed, so the next start reads it
/// (KD-131). One that is not a shelf this build knows, damaged or from a
/// newer version, is kept beside itself as a copy before a save writes a
/// new one.
pub fn start(app: &AppHandle, tell: fn(&AppHandle)) {
    let file = taskbar_guard::paths::data_dir().join("shelf.json");
    let first = std::fs::read(&file);
    let waits = first
        .as_ref()
        .is_err_and(|err| err.kind() != std::io::ErrorKind::NotFound);
    let (kept, shelf) = if waits {
        (None, Shelf::default())
    } else {
        let (kept, shelf) = kaleo_core::shelf::open(file.clone(), first);
        (Some(kept), shelf)
    };
    info!(
        files = shelf.entries().len(),
        found = ?kept.as_ref().map(KeptFile::found),
        "shelf: loaded"
    );
    if kept.as_ref().map(KeptFile::found) == Some(FileFound::Damaged) {
        warn!(
            "shelf: its file is not a shelf this build knows; kept aside as a copy when the shelf is next saved"
        );
    }
    *run() = Some(Run {
        app: app.clone(),
        tell,
        shelf,
        kept,
        unsaved: false,
    });
    if waits {
        let again = file.clone();
        let spawned = std::thread::Builder::new()
            .name("shelf-load".into())
            .spawn(move || try_again(again));
        if let Err(err) = spawned {
            warn!(%err, "shelf: no thread to try its file again; it is left alone for this run");
            let held = Err(std::io::Error::from(std::io::ErrorKind::WouldBlock));
            if let Some(run) = run().as_mut() {
                run.kept = Some(kaleo_core::shelf::open(file, held).0);
            }
        }
    }
}

/// The file could not be read at start-up: tries again for three seconds.
/// Read, it is joined with what was parked meanwhile. Still held, it is
/// left alone for this run.
fn try_again(file: PathBuf) {
    let read = kaleo_core::patient::read_at_start(&file);
    let (kept, saved) = kaleo_core::shelf::open(file, read);
    let told = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        let parked = !run.shelf.entries().is_empty();
        match kept.found() {
            FileFound::Held => {
                warn!(
                    "shelf: its file is held by another program; left alone for this run, nothing is saved"
                );
            }
            FileFound::Damaged => {
                warn!(
                    "shelf: its file is not a shelf this build knows; kept aside as a copy when the shelf is next saved"
                );
            }
            FileFound::Missing | FileFound::Read | FileFound::Partly => {
                run.shelf = saved.joined(&run.shelf);
                info!(
                    files = run.shelf.entries().len(),
                    "shelf: its file was read on a later try"
                );
            }
        }
        run.kept = Some(kept);
        if parked {
            save(run);
        }
        (run.app.clone(), run.tell)
    };
    (told.1)(&told.0);
}

/// Writes the shelf beside its file, flushes it to the disk and swaps it
/// in, so a crash or a power cut mid-way leaves the old file whole
/// (`kaleo_core::kept`, as the settings are written). Nothing is written
/// while the file is still being tried, or was held at the start.
fn save(run: &mut Run) {
    let Some(kept) = run.kept.as_mut() else {
        tracing::debug!("shelf: not saved, its file is still being read");
        return;
    };
    match kept.save(&run.shelf.to_json(), now_ms()) {
        Saved::Written => run.unsaved = false,
        Saved::WrittenBeside(_) => {
            warn!("shelf: the file that was not a shelf is kept beside it as a copy");
            run.unsaved = false;
        }
        Saved::LeftAlone => {
            tracing::debug!("shelf: not saved, its file was held at the start");
        }
        Saved::NotWritten(err) => {
            warn!(%err, "shelf: not saved; it is kept until the dock quits");
            run.unsaved = true;
        }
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
    let Ok(meta) = std::fs::metadata(path) else {
        // Its drive or share is asked only once the file didn't answer.
        let root = std::path::Path::new(path).ancestors().last()?;
        return (!root.as_os_str().is_empty() && std::fs::metadata(root).is_err())
            .then_some(Found::Away);
    };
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
    let (shelf, not_kept) = run().as_ref().map_or((Shelf::default(), false), |run| {
        // Only once it is certain: while the file is still being tried
        // again, what is parked is joined to it and kept.
        let held = run.kept.as_ref().map(KeptFile::found) == Some(FileFound::Held);
        (run.shelf.clone(), held || run.unsaved)
    });
    ShelfView {
        not_kept,
        ..shelf_view(&shelf, find)
    }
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

/// What was just dropped on one of Kaleo's windows, and when: held for the
/// File shelf under the drop to take. Paths never pass through a page.
static DROPPED: Mutex<(u64, Vec<String>)> = Mutex::new((0, Vec::new()));
/// How long a drop waits to be taken, in ms: the page answers within a
/// frame or two, and nothing dropped earlier is taken by a later press.
const DROP_WAIT_MS: u64 = 2000;

/// Files were dropped on window `label`, at a place on its page (physical
/// pixels). They are held, and that window alone is told where: a File
/// shelf there takes them (`take_dropped`). The log counts, no names.
pub fn dropped(app: &AppHandle, label: &str, paths: &[PathBuf], x: f64, y: f64) {
    use tauri_specta::Event;
    let paths: Vec<String> = paths
        .iter()
        .filter_map(|path| path.to_str().map(str::to_owned))
        .collect();
    if paths.is_empty() {
        return;
    }
    *DROPPED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = (now_ms(), paths);
    let told = crate::ipc::ShelfDropped { x, y };
    if let Err(err) = told.emit_to(app, label) {
        warn!(%err, "shelf: the page was not told of a drop");
    }
}

/// The File shelf under the drop takes what was dropped. Returns how many
/// are new. Call it off the UI thread.
pub fn take_dropped() -> usize {
    let (at, paths) = std::mem::take(
        &mut *DROPPED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    if paths.is_empty() || now_ms().saturating_sub(at) > DROP_WAIT_MS {
        return 0;
    }
    add(&paths)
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
    let (decided, told) = {
        let guard = run();
        let Some(run) = guard.as_ref() else {
            return;
        };
        (carry(&run.shelf, path, find), (run.app.clone(), run.tell))
    };
    let file = match decided {
        Carry::Yes => PathBuf::from(path),
        Carry::Gone => {
            // The page showed it as it last read it. It reads again, and
            // the row says "Moved or deleted".
            info!("shelf: a drag was asked for a file that is gone; the pages read again");
            (told.1)(&told.0);
            return;
        }
        Carry::NotParked => {
            warn!("shelf: a drag was asked for a file that is not parked");
            return;
        }
    };
    if DRAGGING.swap(true, Ordering::SeqCst) {
        tracing::debug!("shelf: a drag is under way already; this one is dropped");
        return;
    }
    let started = std::thread::Builder::new()
        .name("shelf-drag".into())
        .spawn(move || {
            let _over = DragOver;
            match drag_out(&file) {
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
    let decided = run()
        .as_ref()
        .map_or(Carry::NotParked, |run| carry(&run.shelf, path, find));
    (decided == Carry::Yes).then(|| PathBuf::from(path))
}
