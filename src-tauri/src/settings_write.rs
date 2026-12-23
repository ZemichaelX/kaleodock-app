//! The one writer of settings.json while the app runs
//! ([`kaleo_core::settings::SettingsWriter`]): pins, the tray order, the
//! clock's seconds and other apps' tray icons all go through it, one change
//! at a time and in the order they were made.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use kaleo_core::settings::{Settings, SettingsStore, SettingsWriter, WriteError};
use tracing::warn;

static WRITER: OnceLock<Option<SettingsWriter>> = OnceLock::new();
static SHUT: AtomicBool = AtomicBool::new(false);

/// This run started without the user's settings
/// (`LoadOutcome::UnreadableKept`), so it saves none. Before the first
/// change.
pub fn shut() {
    SHUT.store(true, Ordering::SeqCst);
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
        if SHUT.load(Ordering::SeqCst) {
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
