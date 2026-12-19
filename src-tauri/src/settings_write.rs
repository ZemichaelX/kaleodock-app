//! The one writer of settings.json while the app runs
//! ([`kaleo_core::settings::SettingsWriter`]): pins, the tray order, the
//! clock's seconds and other apps' tray icons all go through it, one change
//! at a time and in the order they were made.

use std::sync::OnceLock;

use kaleo_core::settings::{Settings, SettingsStore, SettingsWriter};
use tracing::warn;

static WRITER: OnceLock<Option<SettingsWriter>> = OnceLock::new();

/// Queues a change to settings.json; `what` names it in the log. The
/// writer's thread starts with the first change.
pub fn change(what: &'static str, change: impl FnOnce(&mut Settings) + Send + 'static) {
    let writer = WRITER.get_or_init(|| {
        SettingsWriter::new(SettingsStore::in_dir(&taskbar_guard::paths::data_dir()))
            .inspect_err(|err| warn!(%err, "settings: no writer, so changes are not saved"))
            .ok()
    });
    if let Some(writer) = writer {
        writer.change(what, change);
    } else {
        warn!(what, "settings: not saved, no writer");
    }
}

/// Writes what is still queued, on the way out.
pub fn finish() {
    if let Some(Some(writer)) = WRITER.get() {
        writer.finish();
    }
}
