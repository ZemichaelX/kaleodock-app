//! One toast for the user's files that couldn't be read at the start
//! (KD-062): another program held them for longer than
//! [`kaleo_core::patient`] waits. Whoever reads a file says so here, at most
//! a few seconds after the start; what they say is one toast, once.

#[cfg(windows)]
use std::sync::{Mutex, PoisonError};
#[cfg(windows)]
use std::time::Duration;

/// A file this run goes without, and writes nothing to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum File {
    Settings,
    /// Read, but a newer Kaleo Dock wrote it: this run has the user's
    /// settings and keeps none of their changes (KD-064).
    NewerSettings,
    Alarms,
    /// Read as far as it was whole; the damaged one is kept beside it
    /// (KD-127). Said once, not at every start like the others.
    DamagedAlarms,
    Calendar,
    /// Smart moments' switches or the Island's (KD-101): the run shows
    /// the defaults and keeps no change to them.
    Switches,
}

/// The toast's title and text for `files`. It is headed "Kaleo Dock", and a
/// title has one line of 282 px. Without the settings nothing is
/// kept, so that says it all. A newer file's run has them but keeps no
/// change, so it says how to change them. Without the alarms' file the
/// Alarm widgets still have their own list and ring: only what was missed
/// isn't known. A damaged one goes before what the next start says again:
/// that start finds it mended. Without the calendar's link no event is known.
fn words(files: &[File]) -> (&'static str, &'static str) {
    if files.contains(&File::Settings) {
        (
            "Can\u{2019}t read your settings right now",
            "Quit and start it again. Nothing you change now is kept.",
        )
    } else if files.contains(&File::DamagedAlarms) {
        (
            "Your alarms file was damaged",
            "Check your alarms. Some you missed may not show. The old file is kept.",
        )
    } else if files.contains(&File::NewerSettings) {
        (
            "Your settings are from a newer Kaleo Dock",
            "Update to change them.",
        )
    } else if files.contains(&File::Calendar) {
        if files.contains(&File::Alarms) {
            (
                "Can\u{2019}t read two of your files right now",
                "Quit and start it again to see your events and missed alarms. Alarms still ring.",
            )
        } else {
            (
                "Can\u{2019}t read your calendar link right now",
                "Quit and start it again to see your events.",
            )
        }
    } else if files.contains(&File::Alarms) {
        (
            "Can\u{2019}t read your missed alarms right now",
            "Alarms still ring. Quit and start it again to see any you missed.",
        )
    } else {
        (
            "Can\u{2019}t read some switches right now",
            "Quit and start it again. Changes to Smart moments or the Island aren\u{2019}t kept until then.",
        )
    }
}

#[cfg(windows)]
const AFTER_THE_FIRST: Duration = Duration::from_secs(5);
#[cfg(windows)]
const SAY_AGAIN: Duration = Duration::from_mins(1);
/// The files so far.
#[cfg(windows)]
static FILES: Mutex<Vec<File>> = Mutex::new(Vec::new());

/// `file` couldn't be read. Any thread. The toast waits a moment for others
/// like it, and doesn't come over a full-screen app or while Do Not Disturb
/// is on: a toast nobody sees says nothing.
#[cfg(windows)]
pub fn tell(file: File) {
    let first = {
        let mut files = FILES.lock().unwrap_or_else(PoisonError::into_inner);
        if files.contains(&file) {
            return;
        }
        files.push(file);
        files.len() == 1
    };
    if file == File::NewerSettings {
        tracing::info!(
            ?file,
            "a newer version wrote the file: this run leaves it alone"
        );
    } else if file == File::DamagedAlarms {
        tracing::warn!(
            ?file,
            "a file was damaged: what could be read of it is kept"
        );
    } else {
        tracing::warn!(?file, "a file couldn't be read: this run leaves it alone");
    }
    if !first {
        return;
    }
    when_seen("not-read-toast", || {
        let files = FILES.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let (title, text) = words(&files);
        // Kaleo's own word: `Trial` is the source headed "Kaleo Dock".
        let source = kaleo_core::notifications::Source::Trial;
        crate::notifications::post(source, title, text, Vec::new());
        if words(&[File::NewerSettings]).0 == title {
            tracing::info!(
                ?files,
                "the user was told that they are from a newer version"
            );
        } else {
            tracing::info!(?files, "the user was told that they couldn't be read");
        }
    });
}

/// Runs `say`, which posts a toast, in a few seconds and once a toast is
/// seen: no full-screen app in front (by Windows' word or the look at the
/// window in front, KD-211), and Do Not Disturb off. On a thread of its
/// own, `name`.
#[cfg(windows)]
pub fn when_seen(name: &'static str, say: impl FnOnce() + Send + 'static) {
    let told = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            std::thread::sleep(AFTER_THE_FIRST);
            while crate::tray::current().is_some_and(|tray| tray.quiet.on)
                || kaleo_core::win::cover::fullscreen_in_front()
            {
                std::thread::sleep(SAY_AGAIN);
            }
            say();
        });
    if let Err(err) = told {
        tracing::warn!(%err, name, "the user wasn't told");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_toast_says_what_is_true_of_the_files() {
        let settings = words(&[File::Settings]);
        assert!(settings.0.ends_with("your settings right now"));
        assert_eq!(words(&[File::Alarms, File::Settings]), settings);
        // With the settings read, what is changed now is kept.
        let alarms = words(&[File::Alarms]);
        assert!(alarms.0.contains("missed alarms"));
        assert!(!alarms.1.contains("kept"));
        let calendar = words(&[File::Calendar]);
        assert!(calendar.0.contains("calendar") && !calendar.1.contains("ring"));
        let both = words(&[File::Calendar, File::Alarms]);
        assert_eq!(words(&[File::Alarms, File::Calendar]), both);
        assert!(both.1.contains("events") && both.1.contains("missed alarms"));
        assert!(both.1.contains("still ring"));
        assert_eq!(words(&[File::Calendar, File::Settings]), settings);
        // KD-064: a newer file says how to change them, over the alarms'.
        let newer = words(&[File::Alarms, File::NewerSettings]);
        assert_eq!(
            format!("{}. {}", newer.0, newer.1),
            "Your settings are from a newer Kaleo Dock. Update to change them."
        );
        assert_eq!(words(&[File::NewerSettings, File::Settings]), settings);
        // KD-127: a damaged file is said once, so before the ones that come
        // again at the next start.
        let damaged = words(&[File::DamagedAlarms]);
        assert!(damaged.0.contains("damaged") && damaged.1.contains("is kept"));
        for again in [File::Calendar, File::NewerSettings, File::Switches] {
            assert_eq!(words(&[again, File::DamagedAlarms]), damaged);
        }
        assert_eq!(words(&[File::Settings, File::DamagedAlarms]), settings);
        // KD-101: Smart moments' or the Island's switches, by themselves.
        let switches = words(&[File::Switches]);
        assert!(switches.0.contains("switches") && switches.1.contains("aren\u{2019}t kept"));
        // With another file, the other is what is said, as before.
        assert_eq!(words(&[File::Switches, File::Alarms]), alarms);
        assert_eq!(words(&[File::Switches, File::Settings]), settings);
    }
}
