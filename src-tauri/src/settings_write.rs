//! The one writer of settings.json while the app runs
//! ([`kaleo_core::settings::SettingsWriter`]): pins, the tray order, the
//! clock's seconds and other apps' tray icons all go through it, one change
//! at a time and in the order they were made.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kaleo_core::notifications::Source;
use kaleo_core::settings::{LoadOutcome, Settings, SettingsStore, SettingsWriter};
use kaleo_core::win::cover;
use tracing::{info, warn};

const NOT_READ: &str = "Kaleo Dock can\u{2019}t read your settings right now";
const NOT_READ_DO: &str = "Quit and start it again. Nothing you change now is kept.";
const NEWER: &str = "Your settings are from a newer Kaleo Dock";
const NEWER_DO: &str = "Update to change them.";
const SAY_AFTER_START: Duration = Duration::from_secs(5);
const SAY_AGAIN: Duration = Duration::from_mins(1);

static WRITER: OnceLock<Option<SettingsWriter>> = OnceLock::new();
static SHUT: AtomicBool = AtomicBool::new(false);
static NOT_ALL: AtomicBool = AtomicBool::new(false);

/// After the file's first read, before the first change: whether this run
/// has the user's own settings.
pub fn started(outcome: &LoadOutcome) {
    SHUT.store(*outcome == LoadOutcome::UnreadableKept, Ordering::SeqCst);
    NOT_ALL.store(!outcome.all_known(), Ordering::SeqCst);
}

/// This run started without the user's settings, so it saves none.
pub fn is_shut() -> bool {
    SHUT.load(Ordering::SeqCst)
}

/// The user may have widgets this run doesn't know of
/// ([`LoadOutcome::all_known`]).
pub fn not_all_known() -> bool {
    NOT_ALL.load(Ordering::SeqCst)
}

/// What a run that keeps nothing says, if anything: a title, a line, and
/// what the log says once it is said. An unreadable file comes first: that
/// run saves nothing at all. A newer file's run (KD-064) saves nothing
/// either, but has the user's settings, so it says only how to change them.
fn word(shut: bool, not_all: bool) -> Option<(&'static str, &'static str, &'static str)> {
    if shut {
        Some((NOT_READ, NOT_READ_DO, "they couldn't be read"))
    } else if not_all {
        Some((NEWER, NEWER_DO, "they are from a newer version"))
    } else {
        None
    }
}

/// Says once that this run keeps none of the user's changes, if so: the
/// file couldn't be read, or a newer Kaleo Dock wrote it. Once the dock is
/// there, and not over a full-screen app or while Do Not Disturb is on: a
/// toast nobody sees says nothing.
pub fn say_if_not_kept() {
    let Some((title, line, why)) = word(is_shut(), not_all_known()) else {
        return;
    };
    let told = std::thread::Builder::new()
        .name("settings-toast".into())
        .spawn(move || {
            std::thread::sleep(SAY_AFTER_START);
            while crate::tray::current().is_some_and(|tray| tray.quiet.on)
                || cover::shell_sees_fullscreen()
            {
                std::thread::sleep(SAY_AGAIN);
            }
            // Kaleo's own word: `Trial` is the source headed "Kaleo Dock".
            crate::notifications::post(Source::Trial, title, line, Vec::new());
            info!("settings: the user was told that {why}");
        });
    if let Err(err) = told {
        warn!(%err, "settings: the user wasn't told that {why}");
    }
}

/// Queues a change to settings.json; `what` names it in the log. The
/// writer's thread starts with the first change.
pub fn change(what: &'static str, change: impl FnOnce(&mut Settings) + Send + 'static) {
    let writer = WRITER.get_or_init(|| {
        let mut store = SettingsStore::in_dir(&taskbar_guard::paths::data_dir());
        if is_shut() {
            store = store.shut();
        }
        SettingsWriter::new(store)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_that_keeps_nothing_says_why_once() {
        assert_eq!(word(false, false), None);
        assert_eq!(
            word(true, true).map(|(title, ..)| title),
            Some(NOT_READ),
            "an unreadable file is the stronger word"
        );
        assert_eq!(
            word(false, true),
            Some((NEWER, NEWER_DO, "they are from a newer version"))
        );
        assert_eq!(
            format!("{NEWER}. {NEWER_DO}"),
            "Your settings are from a newer Kaleo Dock. Update to change them."
        );
    }
}
