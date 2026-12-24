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

use kaleo_core::shelf::{
    Carry, Found, Glyph, Loaded, Shelf, ShelfView, carry, loaded, view as shelf_view,
};
use kaleo_core::win::shelf::{Dragged, drag_out, picture};
use tauri::AppHandle;
use tracing::{info, warn};

struct Run {
    app: AppHandle,
    /// How the pages hear that the shelf changed.
    tell: fn(&AppHandle),
    file: PathBuf,
    shelf: Shelf,
    saving: Saving,
}

/// Whether the shelf may be written to its file. The file is never
/// written over unless it was read, was not there, or has been set aside
/// under another name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Saving {
    On,
    /// The file could not be read yet and is being tried again. What is
    /// parked meanwhile is kept in memory and joined to it.
    Waiting,
    /// The file could be neither read nor set aside. Nothing is written
    /// while the dock runs, so the file stays as it is.
    Off,
}

/// How often the file is tried again when it can't be read, and how long
/// between tries: three seconds in all.
const TRIES: u32 = 6;
const BETWEEN_TRIES: std::time::Duration = std::time::Duration::from_millis(500);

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

/// One read of the shelf's file.
fn read_file(file: &Path) -> Loaded {
    match std::fs::read_to_string(file) {
        Ok(text) => loaded(Ok(&text)),
        Err(err) => loaded(Err(err.kind())),
    }
}

/// Moves a file that could not be read out of the way, under a name that
/// says when, so nothing is written over it. True when it is out of the
/// way.
fn set_aside(file: &Path) -> bool {
    let aside = file.with_extension(format!("set-aside-{}.json", now_ms()));
    match std::fs::rename(file, &aside) {
        Ok(()) => {
            warn!("shelf: its file could not be read and was set aside beside it");
            true
        }
        Err(err) => {
            warn!(%err, "shelf: its file could not be read or set aside; nothing is saved this run");
            false
        }
    }
}

/// Loads the shelf from its file. `tell` is how the pages hear of a
/// change. Called once at start-up.
///
/// Only a file that is not there is an empty shelf. One that is there
/// and can't be read just now is tried again for a few seconds, off this
/// thread; one that is not a shelf this build knows, or still can't be
/// read after that, is set aside under another name. It is never written
/// over.
pub fn start(app: &AppHandle, tell: fn(&AppHandle)) {
    let file = taskbar_guard::paths::data_dir().join("shelf.json");
    let (shelf, saving) = match read_file(&file) {
        Loaded::Shelf(shelf) => (shelf, Saving::On),
        Loaded::SetAside => (
            Shelf::default(),
            if set_aside(&file) {
                Saving::On
            } else {
                Saving::Off
            },
        ),
        Loaded::TryAgain => (Shelf::default(), Saving::Waiting),
    };
    info!(files = shelf.entries().len(), ?saving, "shelf: loaded");
    *run() = Some(Run {
        app: app.clone(),
        tell,
        file: file.clone(),
        shelf,
        saving,
    });
    if saving == Saving::Waiting {
        let spawned = std::thread::Builder::new()
            .name("shelf-load".into())
            .spawn(move || try_again(&file));
        if let Err(err) = spawned {
            warn!(%err, "shelf: no thread to try its file again; nothing is saved this run");
            if let Some(run) = run().as_mut() {
                run.saving = Saving::Off;
            }
        }
    }
}

/// The file could not be read at start-up: tries again for a few seconds.
/// Read, it is joined with what was parked meanwhile. Still unreadable,
/// it is set aside.
fn try_again(file: &Path) {
    let mut read = Loaded::TryAgain;
    for _ in 0..TRIES {
        std::thread::sleep(BETWEEN_TRIES);
        read = read_file(file);
        if read != Loaded::TryAgain {
            break;
        }
    }
    let told = {
        let mut guard = run();
        let Some(run) = guard.as_mut() else {
            return;
        };
        match read {
            Loaded::Shelf(saved) => {
                let parked = !run.shelf.entries().is_empty();
                run.shelf = saved.joined(&run.shelf);
                run.saving = Saving::On;
                info!(
                    files = run.shelf.entries().len(),
                    "shelf: its file was read on a later try"
                );
                if parked {
                    save(run);
                }
            }
            Loaded::TryAgain | Loaded::SetAside => {
                if set_aside(file) {
                    run.saving = Saving::On;
                    if !run.shelf.entries().is_empty() {
                        save(run);
                    }
                } else {
                    run.saving = Saving::Off;
                }
            }
        }
        (run.app.clone(), run.tell)
    };
    (told.1)(&told.0);
}

/// Writes the shelf beside its file and swaps it in, so a crash mid-way
/// leaves the old file whole. Nothing is written while the file on disk
/// has not been read or set aside.
fn save(run: &Run) {
    if run.saving != Saving::On {
        tracing::debug!(saving = ?run.saving, "shelf: not saved, its file was not read");
        return;
    }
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
    let (shelf, saving) = run()
        .as_ref()
        .map_or((Shelf::default(), Saving::On), |run| {
            (run.shelf.clone(), run.saving)
        });
    ShelfView {
        // Only once it is certain: while the file is still being tried
        // again, what is parked is joined to it and kept.
        not_kept: saving == Saving::Off,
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
