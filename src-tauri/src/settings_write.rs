//! The one writer of settings.json while the app runs
//! ([`kaleo_core::settings::SettingsWriter`]): pins, the tray order, the
//! clock's seconds and other apps' tray icons all go through it, one change
//! at a time and in the order they were made.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use kaleo_core::settings::{
    LoadOutcome, NotKept, Settings, SettingsError, SettingsStore, SettingsWriter, WriteError,
};
use kaleo_core::widgets::FAR_ABOVE;
use tracing::{info, warn};

/// Why this run keeps no changes, if it doesn't.
static NOT_KEPT: OnceLock<Option<NotKept>> = OnceLock::new();
static WRITER: OnceLock<Option<SettingsWriter>> = OnceLock::new();
static UNSEEN: AtomicU32 = AtomicU32::new(0);

/// After the file's first read, before the first change: whether this run
/// has the user's own settings, and all of them.
pub fn started(outcome: &LoadOutcome, settings: &Settings) {
    // Called once, by the start.
    let _ = NOT_KEPT.set(outcome.not_kept());
    UNSEEN.store(outcome.unseen(settings), Ordering::SeqCst);
}

/// This run started without the user's settings, so it saves none.
pub fn is_shut() -> bool {
    not_kept() == Some(NotKept::NotRead)
}

fn not_kept() -> Option<NotKept> {
    NOT_KEPT.get().copied().flatten()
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
    match not_kept() {
        Some(NotKept::NotRead) => crate::not_read::tell(crate::not_read::File::Settings),
        Some(NotKept::Newer) => crate::not_read::tell(crate::not_read::File::NewerSettings),
        None => {}
    }
}

/// Queues a change to settings.json; `what` names it in the log. The
/// writer's thread starts with the first change.
pub fn change(what: &'static str, change: impl FnOnce(&mut Settings) + Send + 'static) {
    change_then(what, change, |_| {});
}

/// As [`change`]; `then` runs once the change counts, on the writer's
/// thread, or hears why it was refused ([`SettingsWriter::change_then`]).
pub fn change_then<T: 'static>(
    what: &'static str,
    change: impl FnOnce(&mut Settings) -> T + Send + 'static,
    then: impl FnOnce(Result<(T, &Settings), &WriteError>) + Send + 'static,
) {
    if let Some(writer) = writer(what) {
        writer.change_then(what, change, move |made| {
            then(made);
            if waits() {
                // The dock and the Settings window follow the file, and it
                // hasn't changed.
                crate::dock::follow_settings();
                crate::settings_window::tell();
            }
        });
    }
}

/// Whether changes wait to be written.
fn waits() -> bool {
    matches!(WRITER.get(), Some(Some(writer)) if writer.waits())
}

/// As [`change_then`], for a change that is made now or not at all
/// ([`SettingsWriter::change_now`]).
pub fn change_now<T: 'static>(
    what: &'static str,
    change: impl FnOnce(&mut Settings) -> T + Send + 'static,
    then: impl FnOnce(Result<(T, &Settings), &WriteError>) + Send + 'static,
) {
    if let Some(writer) = writer(what) {
        writer.change_now(what, change, then);
    }
}

/// The settings as they are now, with what still waits to be written. Reads
/// the file: off the main thread.
pub fn read() -> Result<Settings, SettingsError> {
    match WRITER.get() {
        Some(Some(writer)) => writer.read(),
        _ => store().read(),
    }
}

/// The disk took no change for some seconds (KD-163): the user reads it
/// once. They stay on screen, and are written once there is room.
fn not_saved() {
    crate::not_read::when_seen("settings-not-saved", move || {
        if !waits() {
            return;
        }
        // Kaleo's own word: `Trial` is the source headed "Kaleo Dock".
        crate::notifications::post(
            kaleo_core::notifications::Source::Trial,
            NOT_SAVED.0,
            NOT_SAVED.1,
            Vec::new(),
        );
        info!("settings: the user was told that they aren't saved yet");
    });
}

/// One line of 282 px, then the text.
const NOT_SAVED: (&str, &str) = (
    "Can\u{2019}t save your settings right now",
    "Check that the disk isn\u{2019}t full. Your changes stay, and are saved once there is room.",
);

/// The file as it is in the writer's own order, on its thread
/// ([`SettingsWriter::look`]).
pub fn look(what: &'static str, look: impl FnOnce(&Settings) + Send + 'static) {
    if let Some(writer) = writer(what) {
        writer.look(what, look);
    }
}

fn writer(what: &'static str) -> Option<&'static SettingsWriter> {
    let writer = WRITER.get_or_init(|| {
        SettingsWriter::new(store(), not_saved)
            .inspect_err(|err| warn!(%err, "settings: no writer, so changes are not saved"))
            .ok()
    });
    if writer.is_none() {
        warn!(what, "settings: not saved, no writer");
    }
    writer.as_ref()
}

fn store() -> SettingsStore {
    let store = SettingsStore::in_dir(&taskbar_guard::paths::data_dir());
    if is_shut() { store.shut() } else { store }
}

/// Writes what is still queued, on the way out, and keeps a copy of the
/// file as it is then.
pub fn finish() {
    if let Some(Some(writer)) = WRITER.get() {
        writer.finish();
    }
    store().keep_good_at_quit();
}
