//! A part of Windows that may be late, may restart, and may never answer
//! (sound, Wi-Fi): asked on a thread of its own, so whoever needs the
//! answer never waits for it (KD-219).
//!
//! The owner sends asks and hears [`Answer`]s, each counted. One that stays
//! out for twice [`LIMIT`] is given up on: that thread is left to itself,
//! and a new one tries again after [`REST`]. A part that isn't there
//! though its service runs is tried again a few times ([`TRIES`]). With
//! the service stopped it waits for that to say that it runs
//! ([`Aside::service_came`]), so nothing polls for one that never comes.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// How long an ask may take, twice: a PC that slept in between finds the
/// answer a moment after the first look.
pub const LIMIT: Duration = Duration::from_secs(5);
/// After giving up on a thread, before the next one.
pub const REST: Duration = Duration::from_mins(1);
/// The waits between tries for a part that isn't there.
pub const TRIES: [Duration; 6] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
    Duration::from_mins(1),
];
/// Threads that never came back, before no more are started.
const MOST_STUCK: usize = 3;

/// Which asks were answered, by which thread, and whether the part is
/// there or, if not, trying again is of no use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    run: u32,
    number: u64,
    settled: bool,
}

/// The thread's end of it.
pub struct Work<A> {
    asks: Receiver<(u64, A)>,
    run: u32,
    _alive: Arc<()>,
}

impl<A> Work<A> {
    /// Waits for the next asks: all there are by then, so a burst is one
    /// turn, and what its [`Answer`] is made of. `None` when nobody listens
    /// any more: the thread ends.
    #[must_use]
    pub fn next(&self) -> Option<(Vec<A>, Turn)> {
        let (mut number, first) = self.asks.recv().ok()?;
        let mut asks = vec![first];
        for (later, ask) in self.asks.try_iter() {
            number = later;
            asks.push(ask);
        }
        let run = self.run;
        Some((asks, Turn { run, number }))
    }
}

/// Some asks being worked on.
#[derive(Debug, Clone, Copy)]
pub struct Turn {
    run: u32,
    number: u64,
}

impl Turn {
    /// They are done. `settled`: the part is there, or its service is
    /// stopped and says when it starts; else it is tried again.
    #[must_use]
    pub const fn answer(self, settled: bool) -> Answer {
        Answer {
            run: self.run,
            number: self.number,
            settled,
        }
    }
}

/// What [`Aside::due`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    Nothing,
    /// The thread doesn't answer and was let go: nothing is known now.
    GaveUp,
    /// Time to [`begin`](Aside::begin) again.
    TryAgain,
}

type Run<A> = Arc<dyn Fn(Work<A>) + Send + Sync>;

/// The owner's end.
pub struct Aside<A> {
    name: &'static str,
    work: Run<A>,
    asks: Option<Sender<(u64, A)>>,
    /// Which thread it is; an answer of an earlier one is old.
    run: u32,
    number: u64,
    /// Since when an ask is out, and whether it was looked for once.
    waiting: Option<(Instant, bool)>,
    tries: usize,
    again_at: Option<Instant>,
    /// One count for each thread that hasn't ended.
    alive: Arc<()>,
}

impl<A: Send + 'static> Aside<A> {
    /// `work` runs on a thread called `name`, once [`begin`](Self::begin)
    /// is called.
    pub fn new(name: &'static str, work: impl Fn(Work<A>) + Send + Sync + 'static) -> Self {
        Self {
            name,
            work: Arc::new(work),
            asks: None,
            run: 0,
            number: 0,
            waiting: None,
            tries: 0,
            again_at: None,
            alive: Arc::new(()),
        }
    }

    /// Starts the thread if there is none, and asks it `first`.
    pub fn begin(&mut self, first: impl IntoIterator<Item = A>, now: Instant) {
        self.again_at = None;
        if self.asks.is_none() && !self.start() {
            self.again_at = Some(now + REST);
            return;
        }
        for ask in first {
            self.ask(ask, now);
        }
    }

    fn start(&mut self) -> bool {
        if Arc::strong_count(&self.alive) > MOST_STUCK {
            return false;
        }
        self.run += 1;
        let (sender, asks) = channel();
        let work = Work {
            asks,
            run: self.run,
            _alive: Arc::clone(&self.alive),
        };
        let run = Arc::clone(&self.work);
        let started = std::thread::Builder::new()
            .name(self.name.into())
            .spawn(move || run(work));
        if let Err(err) = started {
            tracing::warn!(%err, part = self.name, "no thread for it");
            return false;
        }
        self.asks = Some(sender);
        true
    }

    /// Asks without waiting. While there is no thread the ask is lost.
    pub fn ask(&mut self, ask: A, now: Instant) {
        let Some(asks) = &self.asks else {
            return;
        };
        self.number += 1;
        if asks.send((self.number, ask)).is_err() {
            // The thread is gone.
            self.let_go(now + REST);
            return;
        }
        self.waiting.get_or_insert((now, false));
    }

    /// An answer came. `false` for one of a thread given up on: it is old.
    pub fn heard(&mut self, answer: Answer, now: Instant) -> bool {
        if self.asks.is_none() || answer.run != self.run {
            // It answers again after all, so a new one may as well.
            if self.asks.is_none() {
                self.again_at = Some(now);
            }
            return false;
        }
        self.waiting = (answer.number < self.number).then_some((now, false));
        if answer.settled {
            self.tries = 0;
            self.again_at = None;
        } else if self.again_at.is_none() {
            self.again_at = TRIES.get(self.tries).map(|wait| now + *wait);
            self.tries += 1;
        }
        true
    }

    /// The part's service started or stopped: the tries begin anew.
    pub fn service_came(&mut self) {
        self.tries = 0;
        self.again_at = None;
    }

    /// When to call [`due`](Self::due) at the latest. `None` while nothing
    /// is out and nothing is to be tried again.
    #[must_use]
    pub fn next(&self) -> Option<Instant> {
        let limit = self.waiting.map(|(since, _)| since + LIMIT);
        limit.into_iter().chain(self.again_at).min()
    }

    pub fn due(&mut self, now: Instant) -> Due {
        if let Some((since, looked)) = self.waiting
            && now >= since + LIMIT
        {
            if looked {
                self.let_go(now + REST);
                return Due::GaveUp;
            }
            self.waiting = Some((now, true));
        }
        if self.again_at.is_some_and(|at| now >= at) {
            self.again_at = None;
            return Due::TryAgain;
        }
        Due::Nothing
    }

    /// The thread is left to itself: it ends when it finds nobody listening.
    fn let_go(&mut self, again_at: Instant) {
        self.asks = None;
        self.waiting = None;
        self.again_at = Some(again_at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const SECOND: Duration = Duration::from_secs(1);

    #[derive(Debug, PartialEq, Eq)]
    enum Ask {
        Echo(u32),
        /// Waits for the test to let it go, as a call that never returns.
        Hang,
        /// The part isn't there.
        Late,
    }

    struct Part {
        aside: Aside<Ask>,
        answers: Receiver<(Answer, Vec<Ask>)>,
        free: Vec<Sender<()>>,
        hangs: Receiver<Sender<()>>,
    }

    fn part() -> Part {
        let (tell, answers) = channel();
        let (hung, hangs) = channel();
        let ends = Mutex::new((tell, hung));
        let aside = Aside::new("test", move |work: Work<Ask>| {
            let Ok((tell, hung)) = ends.lock().map(|ends| ends.clone()) else {
                return;
            };
            while let Some((asks, turn)) = work.next() {
                if asks.contains(&Ask::Hang) {
                    let (free, wait) = channel();
                    let _ = hung.send(free);
                    let _ = wait.recv();
                }
                let open = !asks.contains(&Ask::Late);
                let _ = tell.send((turn.answer(open), asks));
            }
        });
        Part {
            aside,
            answers,
            free: Vec::new(),
            hangs,
        }
    }

    impl Part {
        fn hear(&mut self, now: Instant) -> Option<bool> {
            let (answer, _) = self.answers.recv_timeout(30 * SECOND).ok()?;
            Some(self.aside.heard(answer, now))
        }

        /// Asks a thread for something it never comes back from.
        fn hang(&mut self, now: Instant) {
            self.aside.ask(Ask::Hang, now);
            self.free.extend(self.hangs.recv_timeout(30 * SECOND));
        }
    }

    #[test]
    fn answers_and_then_waits_for_nothing() {
        let (mut part, now) = (part(), Instant::now());
        part.aside.begin([Ask::Echo(1)], now);
        assert_eq!(part.aside.next(), Some(now + LIMIT));
        assert_eq!(part.hear(now), Some(true));
        assert_eq!(part.aside.next(), None);
        assert_eq!(part.aside.due(now + 1000 * SECOND), Due::Nothing);
    }

    #[test]
    fn one_that_never_returns_is_given_up_and_another_takes_over() {
        let (mut part, now) = (part(), Instant::now());
        part.aside.begin([Ask::Echo(1)], now);
        assert_eq!(part.hear(now), Some(true));
        part.hang(now);
        // Asks go on without waiting, and it isn't given up at once: the PC
        // may only have slept.
        part.aside.ask(Ask::Echo(2), now + SECOND);
        assert_eq!(part.aside.due(now + LIMIT), Due::Nothing);
        assert_eq!(part.aside.due(now + LIMIT + SECOND), Due::Nothing);
        let later = now + 2 * LIMIT;
        assert_eq!(part.aside.due(later), Due::GaveUp);
        assert_eq!(part.aside.next(), Some(later + REST));
        let later = later + REST;
        assert_eq!(part.aside.due(later), Due::TryAgain);
        part.aside.begin([Ask::Echo(3)], later);
        assert_eq!(part.hear(later), Some(true));
        // The first comes back after all: old news, and it ends.
        part.free.clear();
        assert_eq!(part.hear(later), Some(false));
        assert_eq!(part.aside.next(), None);
    }

    #[test]
    fn one_that_comes_back_before_the_next_try_is_tried_at_once() {
        let (mut part, now) = (part(), Instant::now());
        part.aside.begin([], now);
        part.hang(now);
        part.aside.due(now + LIMIT);
        assert_eq!(part.aside.due(now + 2 * LIMIT), Due::GaveUp);
        part.free.clear();
        let back = now + 3 * LIMIT;
        assert_eq!(part.hear(back), Some(false));
        assert_eq!(part.aside.due(back), Due::TryAgain);
    }

    #[test]
    fn a_pc_that_slept_gives_up_on_nobody() {
        let (mut part, now) = (part(), Instant::now());
        part.aside.begin([Ask::Echo(1)], now);
        // The answer waits in line while the PC sleeps an hour.
        let woken = now + 3600 * SECOND;
        assert_eq!(part.aside.due(woken), Due::Nothing);
        assert_eq!(part.hear(woken), Some(true));
        assert_eq!(part.aside.next(), None);
    }

    #[test]
    fn a_late_one_is_tried_a_few_times_and_then_its_service_says() {
        let (mut part, mut now) = (part(), Instant::now());
        part.aside.begin([Ask::Late], now);
        for wait in TRIES {
            assert_eq!(part.hear(now), Some(true));
            assert_eq!(part.aside.next(), Some(now + wait));
            now += wait;
            assert_eq!(part.aside.due(now), Due::TryAgain);
            part.aside.begin([Ask::Late], now);
        }
        assert_eq!(part.hear(now), Some(true));
        assert_eq!(part.aside.next(), None, "nothing polls for it");
        part.aside.service_came();
        part.aside.begin([Ask::Echo(1)], now);
        assert_eq!(part.hear(now), Some(true));
        assert_eq!(part.aside.next(), None);
        // Gone once more: the tries begin anew.
        part.aside.ask(Ask::Late, now);
        assert_eq!(part.hear(now), Some(true));
        assert_eq!(part.aside.next(), Some(now + TRIES[0]));
    }

    #[test]
    fn no_more_than_three_threads_are_left_behind() {
        let (mut part, mut now) = (part(), Instant::now());
        for _ in 0..MOST_STUCK {
            part.aside.begin([], now);
            part.hang(now);
            part.aside.due(now + LIMIT);
            now += 2 * LIMIT;
            assert_eq!(part.aside.due(now), Due::GaveUp);
        }
        part.aside.begin([Ask::Echo(1)], now);
        assert!(part.aside.asks.is_none());
        assert_eq!(part.aside.next(), Some(now + REST));
    }
}
