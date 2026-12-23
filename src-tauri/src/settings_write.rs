//! The one writer of settings.json while the app runs
//! ([`kaleo_core::settings::SettingsWriter`]): pins, the tray order, the
//! clock's seconds and other apps' tray icons all go through it, one change
//! at a time and in the order they were made.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kaleo_core::notifications::Source;
use kaleo_core::settings::{LoadOutcome, Settings, SettingsStore, SettingsWriter, WriteError};
use kaleo_core::win::cover;
use tracing::{info, warn};

pub const NOT_READ: &str = "Kaleo Dock can\u{2019}t read your settings right now";
const NOT_READ_DO: &str = "Quit and start it again. Nothing you change now is kept.";
const SAY_AFTER_START: Duration = Duration::from_secs(5);
const SAY_AGAIN: Duration = Duration::from_mins(1);

static WRITER: OnceLock<Option<SettingsWriter>> = OnceLock::new();
static SHUT: AtomicBool = AtomicBool::new(false);
static NOT_ALL: AtomicBool = AtomicBool::new(false);

/// After the file's first read, before the first change: whether this run
/// has the user's own settings.
pub fn started(outcome: &LoadOutcome) {
    let shut = *outcome == LoadOutcome::UnreadableKept;
    SHUT.store(shut, Ordering::SeqCst);
    let newer = matches!(outcome, LoadOutcome::NewerVersionKept { .. });
    NOT_ALL.store(shut || newer, Ordering::SeqCst);
}

/// This run started without the user's settings, so it saves none.
pub fn is_shut() -> bool {
    SHUT.load(Ordering::SeqCst)
}

/// The user may have widgets this run doesn't know of (the file couldn't
/// be read, or is from a newer version), and nothing is saved: what a
/// widget kept, its text or its city, isn't forgotten.
pub fn not_all_known() -> bool {
    NOT_ALL.load(Ordering::SeqCst)
}

/// Says once that this run doesn't have the user's settings, if so. Once
/// the dock is there, and not over a full-screen app or while Do Not
/// Disturb is on: a toast nobody sees says nothing.
pub fn say_if_shut() {
    if !is_shut() {
        return;
    }
    let told = std::thread::Builder::new()
        .name("settings-toast".into())
        .spawn(|| {
            std::thread::sleep(SAY_AFTER_START);
            while crate::tray::current().is_some_and(|tray| tray.quiet.on)
                || cover::shell_sees_fullscreen()
            {
                std::thread::sleep(SAY_AGAIN);
            }
            // Kaleo's own word: `Trial` is the source headed "Kaleo Dock".
            crate::notifications::post(Source::Trial, NOT_READ, NOT_READ_DO, Vec::new());
            info!("settings: the user was told that they couldn't be read");
        });
    if let Err(err) = told {
        warn!(%err, "settings: the user wasn't told that they couldn't be read");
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
