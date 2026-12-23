//! The windows that can see a widget whose figures the core sends by
//! itself. A page asks every two seconds as long as it can see one. When
//! none asks any more, the thread that measures ends.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use tracing::warn;

use super::ring;

/// A page that asks no more gets no more. It asks every two seconds.
const LEASE: i64 = 5_000;

#[derive(Debug, Default)]
struct Asked {
    /// By the window's label, until when.
    until: Option<HashMap<String, i64>>,
    runs: bool,
}

pub struct Pages(Mutex<Asked>);

impl Pages {
    pub const fn new() -> Self {
        Self(Mutex::new(Asked {
            until: None,
            runs: false,
        }))
    }

    /// The window `label` can see it, for the next few seconds. Starts
    /// `run` on a thread called `name` unless it runs already; it ends
    /// itself once `watching` names no window.
    pub fn watch(&self, label: String, name: &str, run: impl FnOnce() + Send + 'static) {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        asked
            .until
            .get_or_insert_default()
            .insert(label, ring::now() + LEASE);
        if asked.runs {
            return;
        }
        match std::thread::Builder::new().name(name.into()).spawn(run) {
            Ok(_) => asked.runs = true,
            Err(err) => warn!(%err, name, "no thread"),
        }
    }

    /// The windows to tell, in order; none must end the thread.
    pub fn watching(&self) -> Vec<String> {
        self.at(ring::now())
    }

    fn at(&self, now: i64) -> Vec<String> {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let until = asked.until.get_or_insert_default();
        until.retain(|_, until| *until > now);
        let mut labels: Vec<String> = until.keys().cloned().collect();
        labels.sort_unstable();
        asked.runs = !labels.is_empty();
        labels
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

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
        assert_eq!(pages.at(now), ["dock", "widgets"]);
        assert!(pages.at(now + 2 * LEASE).is_empty());
        // It ended, so the next one to ask starts it again.
        pages.watch("dock".into(), "pages-test", move || {
            let _ = said.send(());
        });
        assert_eq!(heard.iter().count(), 2);
    }
}
