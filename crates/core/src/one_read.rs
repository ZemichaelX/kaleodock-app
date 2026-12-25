//! One slow read per key at a time, on a thread of its own, for callers
//! that will not wait for it.
//!
//! An app's jump list is Windows' to read, and Windows can take as long as
//! it likes over it: a recent file on a network share that no longer
//! answers held the read, and with it every click on the dock, for as long
//! as Windows waited for the share (KD-281). So the read runs on its own
//! thread, the caller waits a moment and goes on without it, and while a
//! read for a key is still going no second one is started: a second caller
//! waits on the same read.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How one read stands.
enum Came<T> {
    /// Still going.
    NotYet,
    /// It ended with this.
    With(T),
    /// It ended with nothing: it failed outright.
    Nothing,
}

/// One read, and the callers waiting on it.
struct Slot<T> {
    done: Mutex<Came<T>>,
    told: Condvar,
}

type Going<T> = Arc<Mutex<HashMap<String, Arc<Slot<T>>>>>;

/// The reads that are going, by key.
pub struct Reads<T> {
    going: Going<T>,
}

impl<T> Default for Reads<T> {
    fn default() -> Self {
        Self {
            going: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends a read however `work` ended: off the list, so the next caller
/// starts a fresh one, and every waiter told.
struct Finish<T> {
    going: Going<T>,
    key: String,
    slot: Arc<Slot<T>>,
    value: Option<T>,
}

impl<T> Drop for Finish<T> {
    fn drop(&mut self) {
        lock(&self.going).remove(&self.key);
        *lock(&self.slot.done) = self.value.take().map_or(Came::Nothing, Came::With);
        self.slot.told.notify_all();
    }
}

impl<T: Clone + Send + 'static> Reads<T> {
    /// What `work` reads for `key`, if it is there within `wait`. A read
    /// for `key` that is still going is waited on; otherwise `work` starts
    /// on a new thread. `None` when the wait ran out (the read goes on and
    /// its result is dropped) or no thread could be had.
    pub fn read(
        &self,
        key: &str,
        wait: Duration,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let (slot, started) = {
            let mut going = lock(&self.going);
            if let Some(slot) = going.get(key) {
                (Arc::clone(slot), false)
            } else {
                let slot = Arc::new(Slot {
                    done: Mutex::new(Came::NotYet),
                    told: Condvar::new(),
                });
                going.insert(key.to_owned(), Arc::clone(&slot));
                (slot, true)
            }
        };
        if started {
            let finish = Finish {
                going: Arc::clone(&self.going),
                key: key.to_owned(),
                slot: Arc::clone(&slot),
                value: None,
            };
            let spawned = std::thread::Builder::new()
                .name("one-read".into())
                .spawn(move || {
                    // Dropped when `work` is done, or when it panics.
                    let mut finish = finish;
                    finish.value = Some(work());
                });
            if spawned.is_err() {
                // The closure, and `finish` in it, was dropped: the key is
                // off the list again.
                return None;
            }
        }
        let done = lock(&slot.done);
        let (done, _) = slot
            .told
            .wait_timeout_while(done, wait, |done| matches!(done, Came::NotYet))
            .unwrap_or_else(PoisonError::into_inner);
        match &*done {
            Came::With(value) => Some(value.clone()),
            Came::NotYet | Came::Nothing => None,
        }
    }

    /// How many reads are going now.
    #[must_use]
    pub fn going(&self) -> usize {
        lock(&self.going).len()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;

    const SOON: Duration = Duration::from_secs(5);
    const SHORT: Duration = Duration::from_millis(30);

    /// A read that waits until it is let go, as Windows waits on a share
    /// that doesn't answer.
    fn held(
        started: &Arc<AtomicUsize>,
        value: &'static str,
    ) -> (impl FnOnce() -> String + Send + 'static, Sender<()>) {
        let (let_go, wait): (Sender<()>, Receiver<()>) = channel();
        let started = Arc::clone(started);
        let work = move || {
            started.fetch_add(1, Ordering::SeqCst);
            let _ = wait.recv();
            value.to_owned()
        };
        (work, let_go)
    }

    fn wait_until(what: impl Fn() -> bool) -> bool {
        for _ in 0..500 {
            if what() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn a_quick_read_is_handed_over() {
        let reads = Reads::default();
        assert_eq!(
            reads.read("notepad", SOON, || "list".to_owned()),
            Some("list".to_owned())
        );
        assert!(wait_until(|| reads.going() == 0));
    }

    #[test]
    fn a_read_that_hangs_is_not_waited_for_and_no_second_one_starts() {
        let reads = Reads::default();
        let started = Arc::new(AtomicUsize::new(0));
        let (work, let_go) = held(&started, "late");
        // The caller goes on without it after its wait.
        assert_eq!(reads.read("explorer", SHORT, work), None);
        assert_eq!(reads.going(), 1);
        // A second right-click on the same app: it waits on the same read
        // and starts none of its own.
        let (again, _never) = held(&started, "second");
        assert_eq!(reads.read("explorer", SHORT, again), None);
        assert_eq!(started.load(Ordering::SeqCst), 1);
        assert_eq!(reads.going(), 1);
        // Another app's read is not held up by it.
        assert_eq!(
            reads.read("notepad", SOON, || "other".to_owned()),
            Some("other".to_owned())
        );
        // Windows gives up on the share: the read ends, and the next
        // right-click reads anew.
        let _ = let_go.send(());
        assert!(wait_until(|| reads.going() == 0));
        assert_eq!(
            reads.read("explorer", SOON, || "fresh".to_owned()),
            Some("fresh".to_owned())
        );
        assert_eq!(started.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn every_caller_waiting_on_one_read_gets_it() {
        let reads = Arc::new(Reads::default());
        let started = Arc::new(AtomicUsize::new(0));
        let (work, let_go) = held(&started, "shared");
        let first = {
            let reads = Arc::clone(&reads);
            std::thread::spawn(move || reads.read("word", SOON, work))
        };
        assert!(wait_until(|| started.load(Ordering::SeqCst) == 1));
        let second = {
            let reads = Arc::clone(&reads);
            std::thread::spawn(move || reads.read("word", SOON, || "never run".to_owned()))
        };
        // The second caller is waiting on the first one's read.
        std::thread::sleep(SHORT);
        let _ = let_go.send(());
        assert_eq!(first.join().ok().flatten(), Some("shared".to_owned()));
        assert_eq!(second.join().ok().flatten(), Some("shared".to_owned()));
        assert_eq!(started.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_read_that_fails_outright_frees_its_key() {
        let reads: Reads<String> = Reads::default();
        #[allow(clippy::panic, reason = "the read failing outright is the case")]
        let failed = reads.read("broken", SOON, || panic!("the read failed"));
        assert_eq!(failed, None);
        assert!(wait_until(|| reads.going() == 0));
        assert_eq!(
            reads.read("broken", SOON, || "again".to_owned()),
            Some("again".to_owned())
        );
    }
}
