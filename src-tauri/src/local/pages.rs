//! The windows that can see a widget whose figures the core sends by
//! itself. A page asks every two seconds as long as it can see one, and may
//! say when it no longer does. When none asks any more, the thread that
//! measures ends.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tracing::warn;

use super::ring;

/// For a page that went away without a word. It asks every two seconds.
const LEASE: i64 = 5_000;

#[derive(Debug, Default)]
struct Asked {
    /// By the window's label, until when.
    until: Option<HashMap<String, i64>>,
    runs: bool,
    /// One asked since [`Pages::asked_anew`] looked.
    anew: bool,
    /// The last window went without a word.
    ran_out: bool,
}

pub struct Pages(Mutex<Asked>);

impl Pages {
    pub const fn new() -> Self {
        Self(Mutex::new(Asked {
            until: None,
            runs: false,
            anew: false,
            ran_out: false,
        }))
    }

    /// The window `label` can see it, for the next few seconds. Starts
    /// `run` on a thread called `name` unless it runs already; it ends
    /// itself once [`Pages::over`] says so.
    pub fn watch(&self, label: String, name: &str, run: impl FnOnce() + Send + 'static) {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        asked
            .until
            .get_or_insert_default()
            .insert(label, ring::now() + LEASE);
        asked.anew = true;
        if asked.runs {
            return;
        }
        match std::thread::Builder::new().name(name.into()).spawn(run) {
            Ok(_) => asked.runs = true,
            Err(err) => warn!(%err, name, "no thread"),
        }
    }

    /// The window `label` can't see it any more.
    pub fn leave(&self, label: &str) {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        asked.until.get_or_insert_default().remove(label);
        asked.ran_out = false;
    }

    /// Whether a window asked since the last look. It may have just begun
    /// to see it, and is told even if nothing changed.
    pub fn asked_anew(&self) -> bool {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut asked.anew)
    }

    /// Whether the last window that saw it went without a word.
    pub fn ran_out(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ran_out
    }

    /// The windows to tell, in order.
    pub fn watching(&self) -> Vec<String> {
        self.at(ring::now()).0
    }

    /// Whether the thread ends now, as no window can see it. It must then
    /// do so: the next window to ask starts another.
    pub fn over(&self) -> bool {
        self.over_at(ring::now())
    }

    fn over_at(&self, now: i64) -> bool {
        let (labels, mut asked) = self.at(now);
        asked.runs = !labels.is_empty();
        !asked.runs
    }

    fn at(&self, now: i64) -> (Vec<String>, MutexGuard<'_, Asked>) {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let until = asked.until.get_or_insert_default();
        let before = until.len();
        until.retain(|_, until| *until > now);
        let ran_out = until.len() < before;
        let mut labels: Vec<String> = until.keys().cloned().collect();
        labels.sort_unstable();
        asked.ran_out |= ran_out;
        (labels, asked)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_page_that_says_so_is_gone_at_once() {
        let pages = Pages::new();
        for label in ["widgets", "dock"] {
            pages.watch(label.into(), "pages-test", || {});
        }
        assert!(pages.asked_anew());
        assert!(!pages.asked_anew());
        pages.leave("widgets");
        assert_eq!(pages.watching(), ["dock"]);
        pages.leave("dock");
        assert!(pages.watching().is_empty());
        assert!(!pages.ran_out());
    }

    #[test]
    fn a_page_without_a_word_is_gone_after_its_lease() {
        let pages = Pages::new();
        pages.watch("dock".into(), "pages-test", || {});
        assert!(pages.over_at(ring::now() + 2 * LEASE));
        assert!(pages.ran_out());
    }

    #[test]
    fn one_thread_runs_until_no_window_asks() {
        let pages = Pages::new();
        let (said, heard) = mpsc::channel();
        for label in ["widgets", "dock", "widgets"] {
            let said = said.clone();
            pages.watch(label.into(), "pages-test", move || {
                let _ = said.send(());
            });
        }
        let now = ring::now();
        assert_eq!(pages.at(now).0, ["dock", "widgets"]);
        assert!(pages.over_at(now + 2 * LEASE));
        // It ended, so the next one to ask starts it again.
        pages.watch("dock".into(), "pages-test", move || {
            let _ = said.send(());
        });
        assert_eq!(heard.iter().count(), 2);
    }

    #[test]
    fn a_window_back_before_the_thread_ends_starts_no_second_one() {
        let pages = Pages::new();
        let (said, heard) = mpsc::channel();
        let watch = || {
            let said = said.clone();
            pages.watch("dock".into(), "pages-test", move || {
                let _ = said.send(());
            });
        };
        watch();
        pages.leave("dock");
        // The thread sees that nobody looks, and hasn't got round to ending.
        assert!(pages.watching().is_empty());
        watch();
        assert!(!pages.over());
        pages.leave("dock");
        assert!(pages.over());
        drop(said);
        assert_eq!(heard.iter().count(), 1);
    }
}
