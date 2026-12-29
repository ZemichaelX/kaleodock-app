//! What the Now playing widget shows, worked out from what Windows' media
//! session reports (the "Now playing" every app that plays sound can
//! publish: Spotify, browsers, Media Player).

use std::sync::{Arc, mpsc};
use std::time::Duration;

pub mod cover;
pub mod follow;
pub mod window;

/// One track, as the app reports it. Two readings with the same track
/// share their cover.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    /// The app's id with Windows: "Spotify.exe", or a packaged app's
    /// AUMID.
    pub source: String,
}

/// Which buttons the app takes now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Controls {
    pub previous: bool,
    pub next: bool,
    /// Play or pause, whichever applies.
    pub toggle: bool,
}

/// A media session now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Playing {
    pub track: Track,
    pub playing: bool,
    pub controls: Controls,
    /// Where the track was at `sampled_ms`, and how long it is; 0 when the
    /// app doesn't say.
    pub position_ms: u64,
    pub duration_ms: u64,
    /// When the app last reported the position, ms since 1970.
    pub sampled_ms: i64,
}

/// What Windows says changed, for the reading that follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// Another player is the one Windows calls current.
    Current,
    /// A player came or went.
    Players,
    /// The song or its cover.
    Song,
    /// Play, pause or the buttons.
    Playback,
    /// Where the song is.
    Position,
}

/// Told each of them, on Windows' own threads.
pub type Tell = Arc<dyn Fn(Word) + Send + Sync>;

/// One of the players Windows has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Player {
    pub playing: bool,
    /// It says neither: it opens or changes, as while it skips.
    pub between: bool,
    /// The one Windows calls current.
    pub current: bool,
}

/// The player shown may say it opens or changes for this long before
/// another one that plays takes its place.
pub const BETWEEN: Duration = Duration::from_secs(2);

/// Which of the players is shown (KD-420): Windows' current one, unless it
/// is paused and another plays. `last` is the one shown now: it stays when
/// the music stops, so that Play goes to the player that was heard. It
/// also stays while it is between two songs, as long as `patient`: a video
/// that plays beside it must not take its place for a moment at each skip.
#[must_use]
pub fn shown(players: &[Player], last: Option<usize>, patient: bool) -> Option<usize> {
    let last = last.filter(|at| *at < players.len());
    if patient && last.is_some_and(|at| players[at].between) {
        return last;
    }
    let current = players.iter().position(|player| player.current);
    let plays = |at: &usize| players[*at].playing;
    current
        .filter(plays)
        .or_else(|| last.filter(plays))
        .or_else(|| players.iter().position(|player| player.playing))
        .or(last)
        .or(current)
        .or_else(|| (!players.is_empty()).then_some(0))
}

/// Milliseconds from a `WinRT` `TimeSpan` (100 ns ticks); none below 0.
#[must_use]
pub fn span_ms(ticks: i64) -> u64 {
    u64::try_from(ticks / 10_000).unwrap_or(0)
}

/// The app's name from its id with Windows, for when the shell can't name
/// it: "Spotify.exe" is Spotify, and a packaged app's AUMID gives the part
/// after "!".
#[must_use]
pub fn source_label(source: &str) -> String {
    let name = source.rsplit_once('!').map_or(source, |(_, app)| app);
    let name = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let name = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name);
    // The last part of a dotted id: "Microsoft.ZuneMusic" is ZuneMusic.
    let name = name.rsplit('.').next().unwrap_or(name);
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Whether the source is Spotify.
#[must_use]
pub fn is_spotify(source: &str) -> bool {
    source.to_ascii_lowercase().contains("spotify")
}

/// How long Windows gets for one answer about music (KD-217). Its
/// answers come in a few milliseconds; one that hangs used to stop
/// everything about music until Kaleo started again.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(2);

/// How long a player that gave no answer is left alone before it is asked
/// again. Its song is missing meanwhile; the next player is read at once.
pub const SILENT_FOR: Duration = Duration::from_secs(30);

/// Waits for an answer, `limit` at most. `ask` puts the question and is
/// handed the way to say "answered", which any thread may call, any
/// number of times; it returns whether the question could be put at all.
/// True only if the answer came in time.
pub fn answered_within(
    limit: Duration,
    ask: impl FnOnce(Arc<dyn Fn() + Send + Sync>) -> bool,
) -> bool {
    let (answered, answer) = mpsc::sync_channel::<()>(1);
    let done: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        // Full already: it was answered once, which is all that counts.
        let _ = answered.try_send(());
    });
    ask(done) && answer.recv_timeout(limit).is_ok()
}

/// The first question at start had no answer, or failed: how long until it
/// is put again, by how many times it has been put. After the third it is
/// only put again when something wants the music
/// ([`ASK_AGAIN_WHEN_WANTED`]): no clock runs for a PC that has no media
/// service at all.
#[must_use]
pub const fn ask_again_after(asked: u32) -> Option<Duration> {
    match asked {
        1 => Some(Duration::from_secs(5)),
        2 => Some(Duration::from_secs(30)),
        3 => Some(Duration::from_mins(2)),
        _ => None,
    }
}

/// With the timed tries used up: asked again when a widget, the Island or
/// a moment wants the music, this often at most.
pub const ASK_AGAIN_WHEN_WANTED: Duration = Duration::from_mins(1);

/// Whether the first question is put again now: `since` the last time,
/// after `asked` times, and whether something wants the music just now.
#[must_use]
pub fn asks_again(asked: u32, since: Duration, wanted: bool) -> bool {
    match ask_again_after(asked) {
        Some(after) => since >= after,
        None => wanted && since >= ASK_AGAIN_WHEN_WANTED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_become_ms() {
        assert_eq!(span_ms(2_140_000_000), 214_000);
        assert_eq!(span_ms(-5), 0);
    }

    #[test]
    fn sources_get_a_name() {
        assert_eq!(source_label("Spotify.exe"), "Spotify");
        assert_eq!(
            source_label("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(
            source_label("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "ZuneMusic"
        );
        assert_eq!(source_label("chrome"), "Chrome");
        assert_eq!(source_label(""), "");
        assert!(is_spotify("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
        assert!(!is_spotify("Chrome"));
    }

    #[test]
    fn the_player_that_plays_is_shown() {
        let players = |playing: &[bool], current: Option<usize>| -> Vec<Player> {
            let player = |(at, playing): (usize, &bool)| Player {
                playing: *playing,
                between: false,
                current: current == Some(at),
            };
            playing.iter().enumerate().map(player).collect()
        };
        assert_eq!(shown(&[], None, true), None);
        // Windows' current one while it plays, whatever was shown.
        assert_eq!(
            shown(&players(&[true, true], Some(1)), Some(0), true),
            Some(1)
        );
        // It is paused and another plays.
        assert_eq!(
            shown(&players(&[false, true], Some(0)), Some(0), true),
            Some(1)
        );
        // Two others play: the one shown stays.
        assert_eq!(
            shown(&players(&[false, true, true], Some(0)), Some(2), true),
            Some(2)
        );
        // The music stops: Play goes to the one that was heard.
        assert_eq!(
            shown(&players(&[false, false], Some(0)), Some(1), true),
            Some(1)
        );
        // It was closed.
        assert_eq!(
            shown(&players(&[false, false], Some(0)), None, true),
            Some(0)
        );
        assert_eq!(shown(&players(&[false], None), Some(4), true), Some(0));
    }

    #[test]
    fn a_player_between_two_songs_keeps_its_place() {
        let plays = Player {
            playing: true,
            ..Player::default()
        };
        let between = Player {
            between: true,
            ..Player::default()
        };
        let current = |player: Player| Player {
            current: true,
            ..player
        };
        // Spotify skips while a video plays, whichever of the two Windows
        // calls current meanwhile.
        assert_eq!(shown(&[current(between), plays], Some(0), true), Some(0));
        assert_eq!(shown(&[between, current(plays)], Some(0), true), Some(0));
        // It stays between: the one that plays after all.
        assert_eq!(shown(&[current(between), plays], Some(0), false), Some(1));
        // Only the one shown has that right.
        assert_eq!(shown(&[plays, current(between)], Some(0), true), Some(0));
        assert_eq!(shown(&[plays, current(between)], None, true), Some(0));
    }

    /// A stand-in player: its answer comes after `after`, or never.
    fn player(after: Option<Duration>) -> impl FnOnce(Arc<dyn Fn() + Send + Sync>) -> bool {
        move |answered| {
            if let Some(after) = after {
                std::thread::spawn(move || {
                    std::thread::sleep(after);
                    answered();
                });
            } else {
                // Kept for good, as a call that hangs keeps its handler.
                std::mem::forget(answered);
            }
            true
        }
    }

    #[test]
    fn a_player_whose_answer_never_comes_is_given_up_and_the_next_one_is_read() {
        // KD-217: one hanging player stopped everything about music.
        let limit = Duration::from_millis(200);
        let began = std::time::Instant::now();
        assert!(!answered_within(limit, player(None)));
        let waited = began.elapsed();
        assert!(waited >= limit, "it waited the whole limit: {waited:?}");
        assert!(waited < limit * 5, "and not much longer: {waited:?}");
        // The second player answers, and is shown well within a few seconds.
        let began = std::time::Instant::now();
        assert!(answered_within(
            ANSWER_WITHIN,
            player(Some(Duration::from_millis(20)))
        ));
        assert!(began.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn an_answer_that_is_there_at_once_or_comes_twice_counts_once() {
        assert!(answered_within(Duration::from_millis(200), |answered| {
            answered();
            answered();
            true
        }));
    }

    #[test]
    fn a_question_that_could_not_be_put_is_not_waited_for() {
        let began = std::time::Instant::now();
        assert!(!answered_within(Duration::from_secs(5), |_| false));
        assert!(began.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn an_answer_that_comes_after_the_limit_is_too_late() {
        assert!(!answered_within(
            Duration::from_millis(50),
            player(Some(Duration::from_millis(400)))
        ));
    }

    #[test]
    fn a_first_question_that_failed_is_put_again() {
        // KD-217: it was put once, at start, and never again.
        let s = Duration::from_secs;
        assert!(!asks_again(1, s(4), false));
        assert!(asks_again(1, s(5), false));
        assert!(!asks_again(2, s(29), true));
        assert!(asks_again(2, s(30), false));
        assert!(asks_again(3, s(120), false));
        // After that no clock runs: only when the music is wanted, and
        // not more than once a minute.
        assert_eq!(ask_again_after(4), None);
        assert!(!asks_again(4, s(3600), false));
        assert!(!asks_again(4, s(59), true));
        assert!(asks_again(4, s(60), true));
    }
}
