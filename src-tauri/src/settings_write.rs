//! The one writer of settings.json while the app runs
//! ([`kaleo_core::settings::SettingsWriter`]): pins, the tray order, the
//! clock's seconds and other apps' tray icons all go through it, one change
//! at a time and in the order they were made.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use kaleo_core::settings::{LoadOutcome, Settings, SettingsStore, SettingsWriter, WriteError};
use kaleo_core::widgets::FAR_ABOVE;
use tracing::warn;

static WRITER: OnceLock<Option<SettingsWriter>> = OnceLock::new();
static SHUT: AtomicBool = AtomicBool::new(false);
static UNSEEN: AtomicU32 = AtomicU32::new(0);

/// After the file's first read, before the first change: whether this run
/// has the user's own settings, and all of them.
pub fn started(outcome: &LoadOutcome, settings: &Settings) {
    SHUT.store(*outcome == LoadOutcome::UnreadableKept, Ordering::SeqCst);
    UNSEEN.store(outcome.unseen(settings), Ordering::SeqCst);
}

/// This run started without the user's settings, so it saves none.
pub fn is_shut() -> bool {
    SHUT.load(Ordering::SeqCst)
}

/// The user may have widgets this run doesn't know of, numbered up to this
/// one ([`LoadOutcome::unseen`]). 0 when it knows them all.
pub fn unseen() -> u32 {
    UNSEEN.load(Ordering::SeqCst)
}

/// The user may have widgets this run doesn't know of.
pub fn not_all_known() -> bool {
    unseen() > 0
}

/// Widget `id` was removed. While not all are known, what it kept stays on
/// the PC, unseen, so its number is never another widget's.
pub fn never_again(id: u32) {
    let unseen = unseen();
    if unseen == 0 || id <= unseen {
        return;
    }
    UNSEEN.fetch_max(id, Ordering::SeqCst);
    // Further up nothing of the run is saved.
    if unseen < FAR_ABOVE {
        change("widget numbers", move |settings| {
            settings.lost_widgets = settings.lost_widgets.max(id);
        });
    }
}

/// Says once that this run keeps none of the user's changes, if so: the
/// file couldn't be read, or a newer Kaleo Dock wrote it (KD-064).
pub fn say_if_not_kept() {
    if is_shut() {
        crate::not_read::tell(crate::not_read::File::Settings);
    } else if not_all_known() {
        crate::not_read::tell(crate::not_read::File::NewerSettings);
    }
}

/// Queues a change to settings.json; `what` names it in the log. The
/// writer's thread starts with the first change.
pub fn change(what: &'static str, change: impl FnOnce(&mut Settings) + Send + 'static) {
    if let Some(writer) = writer(what) {
        writer.change(what, change);
    }
}

/// As [`change`]; `then` runs after the save, on the writer's thread, and
/// hears whether it was written ([`SettingsWriter::change_then`]).
pub fn change_then<T: 'static>(
    what: &'static str,
    change: impl FnOnce(&mut Settings) -> T + Send + 'static,
    then: impl FnOnce(Result<(T, &Settings), &WriteError>) + Send + 'static,
) {
    if let Some(writer) = writer(what) {
        writer.change_then(what, change, then);
    }
}

/// The file as it is in the writer's own order, on its thread
/// ([`SettingsWriter::look`]).
pub fn look(what: &'static str, look: impl FnOnce(&Settings) + Send + 'static) {
    if let Some(writer) = writer(what) {
        writer.look(what, look);
    }
}

fn writer(what: &'static str) -> Option<&'static SettingsWriter> {
    let writer = WRITER.get_or_init(|| {
        let mut store = SettingsStore::in_dir(&taskbar_guard::paths::data_dir());
        if is_shut() {
            store = store.shut();
        }
        SettingsWriter::new(store)
            .inspect_err(|err| warn!(%err, "settings: no writer, so changes are not saved"))
            .ok()
    });
    if writer.is_none() {
        warn!(what, "settings: not saved, no writer");
    }
    writer.as_ref()
}

/// Writes what is still queued, on the way out.
pub fn finish() {
    if let Some(Some(writer)) = WRITER.get() {
        writer.finish();
    }
}
