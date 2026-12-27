//! Which song is on, followed until it is settled (KD-420).
//!
//! The owner pressed Next twice, heard the music change, and the Island
//! stood on an older song with the player's logo as its cover. A song was
//! read once for each word from Windows, 40 ms after it: where that reading
//! still gave the old song, or the word never came, nothing put it right,
//! and the first picture stayed for the whole song.
//!
//! [`Follow`] says when to read again and when to ask Windows for its
//! players anew. It holds no clock and asks nothing itself: the thread that
//! does tells it what it heard and read, and when. Everything in it follows
//! a word from Windows, a press or a song's end, so nothing runs while
//! nothing plays.

use std::time::{Duration, Instant};

use super::{Playing, Track, Word};

/// After a word about the song: read again this long after it.
const AFTER_A_WORD: [Duration; 3] = [
    Duration::from_millis(300),
    Duration::from_secs(1),
    Duration::from_secs(3),
];
/// After our own Next or Previous.
const AFTER_A_PRESS: [Duration; 4] = [
    Duration::from_millis(300),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];
/// The position jumped and the song is the same this long after: what we
/// hold may be stale. At an ordinary change the position's word can come
/// before the song's.
const AFTER_A_JUMP: Duration = AFTER_A_WORD[1];
/// A song is over this long after its own end.
const PAST_THE_END_MS: u64 = 3_000;
/// One reading that finds no song counts only if this long after it there
/// is still none: between two songs a player can have none.
const NONE_FOR: Duration = Duration::from_millis(300);
/// Windows is asked for its players anew this often at most.
pub const ANEW_EVERY: Duration = Duration::from_secs(20);
/// "Back at the start": within this of it, from at least twice as far.
const START_MS: u64 = 3_000;
/// Two readings this close are one.
const TOGETHER: Duration = Duration::from_millis(150);
/// Our own seek: a jump this soon after it is no sign.
const SOUGHT: Duration = Duration::from_secs(2);

/// Why what we hold looks stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Next or Previous was pressed and the song is still the same.
    Pressed,
    /// The position went back to the start, or past the song's length, and
    /// the song is still the same.
    Jumped,
    /// By its own length the song has been over for a while.
    Over,
    /// The player's window says another song.
    Window,
}

impl Why {
    /// For the log.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pressed => "the song is the same after a press",
            Self::Jumped => "the position jumped and the song is the same",
            Self::Over => "the song should have ended",
            Self::Window => "the player's window says another song",
        }
    }
}

/// What is to be done now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Read,
    /// Ask Windows for its players anew, then read.
    Anew(Why),
}

/// What a reading's cover was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cover {
    #[default]
    None,
    /// The player's own logo: not there yet.
    Logo,
    There,
}

/// What a reading came to, for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Read {
    /// Another song than the reading before.
    pub another: bool,
    /// How long the press that this answers took to change the song.
    pub press: Option<Duration>,
    /// Nothing is on, but only one reading says so: read again before the
    /// song is taken away. Between two songs a player can have none.
    pub hold: bool,
}

/// How our own press stands.
#[derive(Debug, Clone, Copy)]
struct Press {
    at: Instant,
    /// Previous: the same song from its start is an answer, too.
    back: bool,
}

/// One reading of the position, to tell a jump by.
#[derive(Debug, Clone, Copy)]
struct Place {
    at: Instant,
    position_ms: u64,
    sampled_ms: i64,
    playing: bool,
}

#[derive(Debug, Default)]
pub struct Follow {
    /// The song last read.
    song: Option<Track>,
    /// The readings to come, the next one first.
    reads: Vec<Instant>,
    /// What the readings follow, for the log: how long ago it was.
    began: Option<Instant>,
    press: Option<Press>,
    /// The position jumped with the same song: judged then.
    jumped: Option<Instant>,
    place: Option<Place>,
    /// When the song on is over by its own length, and a while.
    over: Option<Instant>,
    /// The song and the report that was found over already: once each.
    was_over: Option<(Track, i64)>,
    /// What we hold looks stale, and why.
    stale: Option<Why>,
    anew: Option<Instant>,
    sought: Option<Instant>,
    /// Since when the readings find no song, while one is shown.
    nothing: Option<Instant>,
    /// When the song on was first read.
    changed: Option<Instant>,
}

/// When a song is over by its own length and [`PAST_THE_END_MS`], from now;
/// zero once it is. `None` while nothing moves, or the player doesn't say.
fn over_in(playing: &Playing, unix_ms: i64) -> Option<Duration> {
    if !playing.playing || playing.duration_ms == 0 || playing.sampled_ms <= 0 {
        return None;
    }
    let left = playing.duration_ms.saturating_sub(playing.position_ms) + PAST_THE_END_MS;
    let gone = u64::try_from(unix_ms.saturating_sub(playing.sampled_ms)).unwrap_or(0);
    Some(Duration::from_millis(left.saturating_sub(gone)))
}

/// Where the song is now: the player's last report, moved on.
fn position_now(playing: &Playing, unix_ms: i64) -> u64 {
    if !playing.playing || playing.sampled_ms <= 0 {
        return playing.position_ms;
    }
    let gone = u64::try_from(unix_ms.saturating_sub(playing.sampled_ms)).unwrap_or(0);
    playing.position_ms.saturating_add(gone)
}

impl Follow {
    /// Windows said something. A word about the position alone starts no
    /// further readings: some players send one every second.
    pub fn word(&mut self, word: Word, now: Instant) {
        if word != Word::Position {
            self.begin(&AFTER_A_WORD, now);
        }
    }

    /// Our own Next, or Previous (`back`), was taken by the player.
    pub fn pressed(&mut self, back: bool, now: Instant) {
        self.press = Some(Press { at: now, back });
        self.begin(&AFTER_A_PRESS, now);
    }

    /// The player's window names another song than Windows: as good as
    /// Windows' own word, which may never come.
    pub fn window(&mut self, now: Instant) {
        self.begin(&AFTER_A_WORD, now);
    }

    /// The window and Windows have differed for long enough.
    pub fn doubt(&mut self) {
        self.stale.get_or_insert(Why::Window);
    }

    /// They agree again.
    pub fn agree(&mut self) {
        if self.stale == Some(Why::Window) {
            self.stale = None;
        }
    }

    /// Another song is shown by the window's words: that answers a press.
    /// Returns how long it took.
    pub fn answered(&mut self, now: Instant) -> Option<Duration> {
        self.press
            .take()
            .map(|press| now.saturating_duration_since(press.at))
    }

    /// The player didn't take that press.
    pub fn refused(&mut self) {
        self.press = None;
    }

    /// Our own seek: the position's jump is ours.
    pub fn sought(&mut self, now: Instant) {
        self.sought = Some(now);
    }

    fn begin(&mut self, after: &[Duration], now: Instant) {
        // A press waits for its answer whatever Windows says meanwhile.
        let press = self.press.map(|press| press.at + AFTER_A_PRESS[3]);
        self.reads = after.iter().map(|after| now + *after).collect();
        if let Some(last) = press
            && last > now
            && !self.reads.contains(&last)
        {
            self.reads.push(last);
            self.reads.sort_unstable();
        }
        self.began = Some(now);
    }

    /// A reading was made at `now`; `unix_ms` is the same moment as the
    /// player's own reports count it.
    pub fn read(&mut self, playing: Option<&Playing>, now: Instant, unix_ms: i64) -> Read {
        self.reads.retain(|at| *at > now);
        let Some(playing) = playing else {
            return self.nothing(now);
        };
        self.nothing = None;
        let mut read = Read::default();
        if self.song.as_ref() == Some(&playing.track) {
            self.same_song(playing, now, unix_ms, &mut read);
        } else {
            read.another = true;
            self.song = Some(playing.track.clone());
            self.jumped = None;
            self.stale = None;
            self.place = None;
            self.changed = Some(now);
            if let Some(press) = self.press.take() {
                read.press = Some(now.saturating_duration_since(press.at));
            }
            // Its cover is still to come, and after two presses the next
            // song may be: read on from here, too. Never less than was
            // meant to come: two readings that agree prove nothing.
            self.reads
                .extend(AFTER_A_WORD.iter().map(|after| now + *after));
            self.reads.sort_unstable();
            // Two that nearly fall together are one, the later.
            self.reads.reverse();
            self.reads
                .dedup_by(|earlier, later| *later < *earlier + TOGETHER);
            self.reads.reverse();
        }
        self.keep_place(playing, now, unix_ms);
        read
    }

    fn nothing(&mut self, now: Instant) -> Read {
        self.place = None;
        self.over = None;
        self.jumped = None;
        self.stale = None;
        if self.song.is_none() {
            return Read::default();
        }
        let since = *self.nothing.get_or_insert(now);
        let again = since + NONE_FOR;
        let hold = now < again;
        if hold {
            if !self.reads.contains(&again) {
                self.reads.push(again);
                self.reads.sort_unstable();
            }
        } else {
            self.song = None;
            self.press = None;
        }
        Read {
            hold,
            ..Read::default()
        }
    }

    /// The signs that a song which stays the same is an old one.
    fn same_song(&mut self, playing: &Playing, now: Instant, unix_ms: i64, read: &mut Read) {
        let back = self.at_the_start_again(playing, now);
        if let Some(press) = self.press {
            if back && press.back {
                // Previous took it to its start.
                self.press = None;
                read.press = Some(now.saturating_duration_since(press.at));
                return;
            }
            if now >= press.at + AFTER_A_PRESS[3] {
                self.press = None;
                self.stale = Some(Why::Pressed);
            }
        }
        if self.jumped.is_some_and(|at| now >= at) {
            self.jumped = None;
            self.stale = Some(Why::Jumped);
        }
        let past = playing.duration_ms > 0 && playing.position_ms > playing.duration_ms;
        let new = self
            .place
            .is_some_and(|place| place.sampled_ms != playing.sampled_ms);
        let ours = self.sought.is_some_and(|at| now < at + SOUGHT);
        if (back || (past && new)) && !ours && self.press.is_none() && self.jumped.is_none() {
            let at = now + AFTER_A_JUMP;
            self.jumped = Some(at);
            // As after a word: the song may come later than the judging of
            // the jump, and its own word never.
            self.reads
                .extend(AFTER_A_WORD.iter().map(|after| now + *after));
            self.reads.sort_unstable();
        }
        if self.over.is_some_and(|at| now >= at) {
            let report = (playing.track.clone(), playing.sampled_ms);
            if over_in(playing, unix_ms).is_some_and(|left| left.is_zero()) {
                self.stale = Some(Why::Over);
                self.was_over = Some(report);
            }
        }
    }

    /// Whether the position went back to the song's start since the last
    /// reading.
    fn at_the_start_again(&self, playing: &Playing, now: Instant) -> bool {
        self.place.is_some_and(|place| {
            let moved = if place.playing {
                u64::try_from(now.saturating_duration_since(place.at).as_millis()).unwrap_or(0)
            } else {
                0
            };
            place.sampled_ms != playing.sampled_ms
                && playing.position_ms < START_MS
                && place.position_ms + moved > 2 * START_MS
        })
    }

    fn keep_place(&mut self, playing: &Playing, now: Instant, unix_ms: i64) {
        self.place = Some(Place {
            at: now,
            position_ms: position_now(playing, unix_ms),
            sampled_ms: playing.sampled_ms,
            playing: playing.playing,
        });
        let known = self.was_over.as_ref().is_some_and(|(track, sampled)| {
            *track == playing.track && *sampled == playing.sampled_ms
        });
        self.over = if known {
            None
        } else {
            // A song that has just come may still have the place of the one
            // before it.
            let not_yet = self
                .changed
                .map(|at| at + Duration::from_millis(PAST_THE_END_MS));
            over_in(playing, unix_ms).map(|left| (now + left).max(not_yet.unwrap_or(now)))
        };
    }

    /// Windows was asked for its players anew.
    pub fn asked_anew(&mut self, now: Instant) {
        self.anew = Some(now);
        self.stale = None;
    }

    /// When there is something to do next; `None` for nothing.
    #[must_use]
    pub fn due(&self, now: Instant) -> Option<Instant> {
        let anew = self
            .stale
            .map(|_| self.anew.map_or(now, |at| at + ANEW_EVERY));
        [self.reads.first().copied(), self.over, anew]
            .into_iter()
            .flatten()
            .min()
    }

    /// What is to be done at `now`.
    #[must_use]
    pub fn todo(&self, now: Instant) -> Option<Do> {
        if let Some(why) = self.stale
            && self.anew.is_none_or(|at| now >= at + ANEW_EVERY)
        {
            return Some(Do::Anew(why));
        }
        let read = self.reads.first().is_some_and(|at| *at <= now)
            || self.over.is_some_and(|at| at <= now);
        read.then_some(Do::Read)
    }

    /// Whether readings follow the one that finds `track` at `now`.
    #[must_use]
    pub fn more(&self, track: &Track, now: Instant) -> bool {
        self.song.as_ref() != Some(track) || self.reads.iter().any(|at| *at > now)
    }

    /// Whether a word or a press is being followed.
    #[must_use]
    pub fn following(&self) -> bool {
        !self.reads.is_empty()
    }

    /// How long ago the word or the press was that these readings follow.
    #[must_use]
    pub fn since(&self, now: Instant) -> Option<Duration> {
        self.began.map(|at| now.saturating_duration_since(at))
    }

    /// Whether our own press still waits for another song.
    #[must_use]
    pub const fn changing(&self) -> bool {
        self.press.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn track(song: u32) -> Track {
        Track {
            title: format!("song {song}"),
            artist: "An artist".into(),
            source: "Player.exe".into(),
        }
    }

    /// A player and Windows between it and Kaleo, as they go wrong: what
    /// Windows says from when on, its words, and whether what it handed out
    /// has gone stale.
    struct Pc {
        begin: Instant,
        follow: Follow,
        /// From when on Windows gives this: the song (0 for none), its
        /// position then and its length.
        gives: Vec<(u64, u32, u64, u64)>,
        words: Vec<(u64, Word)>,
        /// Next (false) and Previous (true).
        presses: Vec<(u64, bool)>,
        /// From when on what Kaleo holds stays as it was, until it asks anew.
        stale: Option<u64>,
        /// What was shown, from when on.
        shown: Vec<(u64, u32)>,
        reads: Vec<u64>,
        anew: Vec<(u64, Why)>,
    }

    impl Pc {
        fn new(gives: &[(u64, u32, u64, u64)]) -> Self {
            Self {
                begin: Instant::now(),
                follow: Follow::default(),
                gives: gives.to_vec(),
                words: Vec::new(),
                presses: Vec::new(),
                stale: None,
                shown: Vec::new(),
                reads: Vec::new(),
                anew: Vec::new(),
            }
        }

        fn read(&mut self, at: u64) {
            let seen = self.stale.map_or(at, |stale| at.min(stale));
            let (since, song, position, length) = self
                .gives
                .iter()
                .rev()
                .find(|(from, ..)| *from <= seen)
                .copied()
                .unwrap_or_default();
            let playing = (song > 0).then(|| Playing {
                track: track(song),
                playing: true,
                position_ms: position,
                duration_ms: length,
                sampled_ms: i64::try_from(1_000_000 + since).unwrap_or(0),
                ..Playing::default()
            });
            let now = self.begin + ms(at);
            let unix = i64::try_from(1_000_000 + at).unwrap_or(0);
            let read = self.follow.read(playing.as_ref(), now, unix);
            self.reads.push(at);
            if !read.hold && self.shown.last().map(|(_, song)| *song) != Some(song) {
                self.shown.push((at, song));
            }
        }

        /// As the thread does it, up to `end`.
        fn run(mut self, end: u64) -> Self {
            self.read(0);
            let mut at = 0;
            loop {
                let now = self.begin + ms(at);
                if let Some(todo) = self.follow.todo(now) {
                    if let Do::Anew(why) = todo {
                        self.anew.push((at, why));
                        self.stale = None;
                        self.follow.asked_anew(now);
                    }
                    self.read(at);
                    assert!(self.reads.len() < 200, "it reads without end");
                    continue;
                }
                let word = self.words.iter().map(|(at, _)| *at).min();
                let press = self.presses.iter().map(|(at, _)| *at).min();
                let due = self.follow.due(now).map(|due| {
                    u64::try_from((due - self.begin).as_micros().div_ceil(1000)).unwrap_or(0)
                });
                let Some(next) = [word, press, due].into_iter().flatten().min() else {
                    break;
                };
                if next > end {
                    break;
                }
                at = next.max(at);
                let now = self.begin + ms(at);
                if press == Some(next) {
                    let (_, back) = self.presses.remove(0);
                    self.follow.pressed(back, now);
                } else if word == Some(next) {
                    let (_, word) = self.words.remove(0);
                    // A word goes with what Kaleo holds: a stale one is mute.
                    if self.stale.is_none_or(|stale| next < stale) {
                        self.follow.word(word, now);
                        self.read(at);
                    }
                }
            }
            self
        }

        /// When this song was first shown.
        fn at(&self, song: u32) -> Option<u64> {
            self.shown
                .iter()
                .find(|(_, shown)| *shown == song)
                .map(|(at, _)| *at)
        }
    }

    const LONG: u64 = 200_000;

    #[test]
    fn a_song_given_after_its_word_is_shown_all_the_same() {
        // KD-420: read once, 40 ms after the word, and never again.
        for late in [100, 500, 2_000] {
            let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_000 + late, 2, 0, LONG)]);
            pc.words = vec![(60_000, Word::Playback)];
            let pc = pc.run(70_000);
            let at = pc.at(2).unwrap_or(u64::MAX);
            assert!(at <= 60_000 + late + 1_000, "{late} ms late: shown at {at}");
            assert_eq!(pc.shown.len(), 2);
            assert!(pc.anew.is_empty());
        }
    }

    #[test]
    fn a_song_whose_word_never_comes_is_found_after_our_own_press() {
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_300, 2, 0, LONG), (61_300, 3, 0, LONG)]);
        pc.presses = vec![(60_000, false), (61_000, false)];
        let pc = pc.run(80_000);
        assert!(pc.at(2).is_some_and(|at| at <= 61_300), "{:?}", pc.shown);
        assert!(pc.at(3).is_some_and(|at| at <= 62_300), "{:?}", pc.shown);
        assert!(!pc.follow.changing());
        assert!(pc.anew.is_empty());
    }

    #[test]
    fn a_song_whose_word_never_comes_is_found_at_the_end_of_the_one_before() {
        let pc = Pc::new(&[(0, 1, 0, 60_000), (60_000, 2, 0, LONG)]).run(70_000);
        assert!(pc.at(2).is_some_and(|at| at <= 63_100), "{:?}", pc.shown);
        assert!(pc.anew.is_empty());
    }

    #[test]
    fn what_has_gone_stale_is_asked_for_anew_after_a_press() {
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_300, 2, 0, LONG)]);
        pc.stale = Some(50_000);
        pc.presses = vec![(60_000, false)];
        let pc = pc.run(80_000);
        assert_eq!(pc.anew, [(64_000, Why::Pressed)]);
        assert!(pc.at(2).is_some_and(|at| at <= 64_100), "{:?}", pc.shown);
    }

    #[test]
    fn what_has_gone_stale_is_asked_for_anew_when_the_song_should_be_over() {
        let mut pc = Pc::new(&[(0, 1, 0, 60_000), (60_000, 2, 0, LONG)]);
        pc.stale = Some(50_000);
        let pc = pc.run(80_000);
        assert_eq!(pc.anew, [(63_000, Why::Over)]);
        assert!(pc.at(2).is_some_and(|at| at <= 63_100), "{:?}", pc.shown);
    }

    #[test]
    fn a_song_that_starts_again_is_asked_about_once() {
        // On repeat: the position goes back and the song is the same.
        let mut pc = Pc::new(&[(0, 1, 0, 60_000), (60_000, 1, 0, 60_000)]);
        pc.words = vec![(60_000, Word::Position)];
        let pc = pc.run(100_000);
        assert_eq!(pc.anew, [(61_000, Why::Jumped)]);
        assert_eq!(pc.shown.len(), 1);
    }

    #[test]
    fn a_song_long_after_the_jump_whose_word_never_comes_is_found() {
        // The night run of 26 December: the position's word at once, the
        // song 2 s after it without one. The last reading was after 1 s.
        for late in [100, 500, 2_000] {
            let mut pc = Pc::new(&[
                (0, 1, 60_000, LONG),
                (20_000, 1, 0, LONG),
                (20_000 + late, 2, 0, LONG),
            ]);
            pc.words = vec![(20_000, Word::Position)];
            let pc = pc.run(60_000);
            let at = pc.at(2).unwrap_or(u64::MAX);
            assert!(
                at <= 20_000 + late + 1_100,
                "{late} ms late: shown at {at}, read at {:?}",
                pc.reads
            );
            assert!(pc.anew.len() <= 1, "{:?}", pc.anew);
        }
    }

    #[test]
    fn an_ordinary_change_asks_for_nothing_anew() {
        // The position's word first, the song's 200 ms after it.
        let mut pc = Pc::new(&[
            (0, 1, 0, 60_000),
            (60_000, 1, 0, 60_000),
            (60_200, 2, 0, LONG),
            (60_500, 2, 0, LONG),
        ]);
        pc.words = vec![
            (60_000, Word::Position),
            (60_200, Word::Song),
            (60_500, Word::Song),
        ];
        let pc = pc.run(120_000);
        assert_eq!(pc.at(2), Some(60_200));
        assert!(pc.anew.is_empty(), "{:?}", pc.anew);
        assert!(pc.reads.len() <= 10, "{:?}", pc.reads);
    }

    #[test]
    fn windows_is_asked_anew_once_in_twenty_seconds_at_most() {
        // Next, and nothing ever changes, again and again.
        let mut pc = Pc::new(&[(0, 1, 0, LONG)]);
        pc.presses = (0..12)
            .map(|press| (10_000 + press * 5_000, false))
            .collect();
        let pc = pc.run(LONG - 10_000);
        assert!(pc.anew.len() >= 2);
        for pair in pc.anew.windows(2) {
            assert!(pair[1].0 - pair[0].0 >= 20_000, "{:?}", pc.anew);
        }
    }

    #[test]
    fn a_sign_that_had_to_wait_is_dropped_once_the_song_has_changed() {
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (30_000, 2, 0, LONG)]);
        pc.presses = vec![(10_000, false), (20_000, false)];
        pc.words = vec![(30_000, Word::Song)];
        let pc = pc.run(LONG - 10_000);
        assert_eq!(pc.anew, [(14_000, Why::Pressed)]);
    }

    #[test]
    fn the_second_of_two_quick_presses_is_not_lost() {
        // The owner's own case: the first of the two songs answers the
        // press, and the second comes a second later, without a word.
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_400, 2, 0, LONG), (61_400, 3, 0, LONG)]);
        pc.presses = vec![(60_000, false), (60_300, false)];
        let pc = pc.run(80_000);
        assert!(pc.at(3).is_some_and(|at| at <= 62_400), "{:?}", pc.shown);
    }

    #[test]
    fn a_song_long_after_the_second_word_is_not_lost() {
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_600, 2, 0, LONG), (62_600, 3, 0, LONG)]);
        pc.words = vec![(60_000, Word::Playback), (60_500, Word::Playback)];
        let pc = pc.run(80_000);
        assert!(pc.at(3).is_some_and(|at| at <= 63_600), "{:?}", pc.shown);
    }

    #[test]
    fn it_reads_to_the_end_and_then_no_more() {
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_000, 2, 0, LONG)]);
        pc.words = vec![(60_000, Word::Song)];
        let pc = pc.run(LONG);
        // At the word and three times after it, though the first reading
        // was right already: it can't know.
        let after: Vec<u64> = pc
            .reads
            .iter()
            .copied()
            .filter(|at| *at >= 60_000)
            .collect();
        assert_eq!(after, [60_000, 60_300, 61_000, 63_000]);
        assert_eq!(pc.follow.reads, []);
    }

    #[test]
    fn readings_that_nearly_fall_together_are_one() {
        // The thread reads 40 ms after the word.
        let begin = Instant::now();
        let song = |song| Playing {
            track: track(song),
            ..Playing::default()
        };
        let mut follow = Follow::default();
        follow.read(Some(&song(1)), begin, 1);
        let word = begin + ms(60_000);
        follow.word(Word::Song, word);
        follow.read(Some(&song(2)), word + ms(40), 60_041);
        assert_eq!(
            follow.reads,
            [340, 1_040, 3_040].map(|after| word + ms(after))
        );
    }

    #[test]
    fn nothing_runs_while_nothing_plays() {
        let pc = Pc::new(&[(0, 0, 0, 0)]).run(LONG);
        assert_eq!(pc.reads, [0]);
        assert_eq!(pc.follow.due(pc.begin + ms(LONG)), None);
        // Nor once a player has gone.
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_000, 0, 0, 0)]);
        pc.words = vec![(60_000, Word::Players)];
        let pc = pc.run(LONG);
        assert_eq!(pc.follow.due(pc.begin + ms(LONG)), None);
        assert_eq!(pc.at(0), Some(60_300));
    }

    #[test]
    fn a_player_with_nothing_for_an_instant_keeps_its_song() {
        // Between two songs: none, then the next.
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_000, 0, 0, 0), (60_200, 2, 0, LONG)]);
        pc.words = vec![(60_000, Word::Playback), (60_200, Word::Song)];
        let pc = pc.run(80_000);
        assert_eq!(pc.shown, [(0, 1), (60_200, 2)]);
    }

    #[test]
    fn previous_that_takes_the_song_to_its_start_is_an_answer() {
        let mut pc = Pc::new(&[(0, 1, 0, LONG), (60_100, 1, 0, LONG)]);
        pc.presses = vec![(60_000, true)];
        pc.words = vec![(60_100, Word::Position)];
        let pc = pc.run(100_000);
        assert!(!pc.follow.changing());
        assert!(pc.anew.is_empty(), "{:?}", pc.anew);
    }

    #[test]
    fn a_doubt_about_the_window_goes_when_the_two_agree() {
        let begin = Instant::now();
        let mut follow = Follow::default();
        follow.doubt();
        assert_eq!(follow.todo(begin), Some(Do::Anew(Why::Window)));
        follow.agree();
        assert_eq!(follow.todo(begin), None);
        // Asked a moment ago: it waits its 20 s.
        follow.asked_anew(begin);
        follow.doubt();
        assert_eq!(follow.todo(begin + ms(19_000)), None);
        assert_eq!(follow.due(begin), Some(begin + ANEW_EVERY));
        assert_eq!(follow.todo(begin + ms(20_000)), Some(Do::Anew(Why::Window)));
    }

    #[test]
    fn our_own_seek_is_no_sign() {
        let mut follow = Follow::default();
        let begin = Instant::now();
        let playing = |position_ms, sampled_ms| Playing {
            track: track(1),
            playing: true,
            position_ms,
            duration_ms: LONG,
            sampled_ms,
            ..Playing::default()
        };
        follow.read(Some(&playing(60_000, 1)), begin, 1);
        follow.sought(begin + ms(900));
        follow.read(Some(&playing(0, 1_001)), begin + ms(1_000), 1_001);
        assert_eq!(follow.jumped, None);
    }

    #[test]
    fn a_press_the_player_did_not_take_is_waited_for_no_longer() {
        let mut follow = Follow::default();
        let begin = Instant::now();
        follow.pressed(false, begin);
        assert!(follow.changing());
        follow.refused();
        assert!(!follow.changing());
    }
}
