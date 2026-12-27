//! What the player's window says is on, beside what Windows says (KD-420,
//! point 5). While Spotify plays, its window is called "Artist - Title",
//! and the dock hears each change of a window's title. Other apps have seen
//! Windows' media session stay on an old song until they were restarted;
//! the window doesn't.
//!
//! The two change a moment apart, either one first. So for a second they may
//! differ. After that Windows is asked for its players anew, and if they
//! still differ the window's words are shown, unless it is the window that
//! still has the song the session has just left. A title that isn't
//! "Artist - Title" (an advert, "Spotify Premium" while paused) counts for
//! nothing. No title is ever logged.

use std::time::{Duration, Instant};

use super::{Track, is_spotify};
use crate::apps::Identity;

/// The two may differ this long.
const APART: Duration = Duration::from_secs(1);
/// A song that one of the two left this recently and the other still has is
/// an old one. One left longer ago may be on again.
const LEFT: Duration = Duration::from_secs(10);
/// Songs remembered as left.
const MOST: usize = 12;
const BETWEEN: &str = " - ";

/// What is to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shows {
    /// What Windows says.
    Session,
    /// What is shown already, for a moment: Windows gives a song that the
    /// window has left.
    Hold,
    /// The window's words: Windows has gone stale.
    Window(Track),
}

#[derive(Debug, Clone)]
struct Says {
    title: String,
    since: Instant,
    /// Windows' session went on and the window didn't: it is behind.
    behind: bool,
}

#[derive(Debug, Default)]
pub struct Window {
    says: Option<Says>,
    /// What Windows' session has, and since when.
    session: Option<(Track, Instant)>,
    /// What the window has left, and what the session has.
    titles_left: Vec<(String, Instant)>,
    songs_left: Vec<(Track, Instant)>,
    /// Since when the two differ.
    differ: Option<Instant>,
    /// Windows was asked anew for this difference.
    asked: bool,
    /// The window's words are shown.
    words: Option<Track>,
}

/// Whether a window with this identity is Spotify's.
#[must_use]
pub fn is_spotifys(identity: &Identity) -> bool {
    identity.aumid.as_deref().is_some_and(is_spotify)
        || identity.exe.as_deref().is_some_and(|exe| {
            exe.to_string_lossy()
                .rsplit(['\\', '/'])
                .next()
                .is_some_and(is_spotify)
        })
}

/// Whether a title has the form "Artist - Title".
#[must_use]
pub fn names_a_song(title: &str) -> bool {
    title
        .split_once(BETWEEN)
        .is_some_and(|(artist, song)| !artist.trim().is_empty() && !song.trim().is_empty())
}

/// The same words in one form: case, the kinds of dash and the white space
/// make no other song.
fn plain(text: &str) -> String {
    let dashes = text.to_lowercase().replace(['–', '—', '‐', '‑', '−'], "-");
    dashes.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the window's title is about this song. Only the song's name is
/// compared: Windows may name one artist where the window names three.
#[must_use]
pub fn same_song(title: &str, track: &Track) -> bool {
    let title = plain(title);
    let song = plain(&track.title);
    if title.ends_with(&format!("{BETWEEN}{song}"))
        || title.starts_with(&format!("{song}{BETWEEN}"))
    {
        return true;
    }
    // Cut short by the player.
    title
        .strip_suffix('…')
        .and_then(|title| title.split_once(BETWEEN))
        .is_some_and(|(_, begin)| !begin.trim().is_empty() && song.starts_with(begin.trim()))
}

fn leave<T>(left: &mut Vec<(T, Instant)>, what: T, now: Instant) {
    left.retain(|(_, at)| now < *at + LEFT);
    left.truncate(MOST - 1);
    left.insert(0, (what, now));
}

impl Window {
    /// The window's title changed, or the window came or went. Says whether
    /// it names another song now.
    pub fn says(&mut self, title: Option<&str>, now: Instant) -> bool {
        let title = title.filter(|title| names_a_song(title));
        if self.says.as_ref().map(|says| says.title.as_str()) == title {
            return false;
        }
        if let Some(says) = self.says.take() {
            leave(&mut self.titles_left, says.title, now);
        }
        self.says = title.map(|title| Says {
            title: title.to_owned(),
            since: now,
            behind: false,
        });
        self.says.is_some()
    }

    /// Windows' session was read: what is to be shown.
    pub fn judge(&mut self, track: Option<&Track>, now: Instant) -> Shows {
        let track = track.filter(|track| is_spotify(&track.source));
        let new = self.session.as_ref().map(|(track, _)| track) != track;
        if new {
            if let Some((left, _)) = self.session.take() {
                leave(&mut self.songs_left, left, now);
            }
            self.session = track.map(|track| (track.clone(), now));
        }
        let Some((track, since)) = &self.session else {
            self.settle();
            return Shows::Session;
        };
        let Some(says) = &mut self.says else {
            // Paused, or an advert: the window's words stay only while
            // Windows still has the song they took the place of.
            self.differ = None;
            self.asked = false;
            if new {
                self.words = None;
            }
            return self.words.clone().map_or(Shows::Session, Shows::Window);
        };
        if same_song(&says.title, track) {
            self.settle();
            return Shows::Session;
        }
        let recent = |at: Instant| now < at + LEFT;
        let session_old = self
            .titles_left
            .iter()
            .any(|(title, at)| recent(*at) && same_song(title, track));
        let window_old = self
            .songs_left
            .iter()
            .any(|(left, at)| recent(*at) && same_song(&says.title, left));
        let session_last = *since > says.since;
        if window_old && (session_last || !session_old) {
            says.behind = true;
        }
        let began = *self.differ.get_or_insert(now);
        if says.behind {
            self.words = None;
            return Shows::Session;
        }
        // Its words are shown already and Windows still has the old song:
        // the window's next song needs no second look.
        if (self.words.is_some() && !new) || now >= began + APART {
            let (artist, title) = says.title.split_once(BETWEEN).unwrap_or(("", &says.title));
            let words = Track {
                title: title.trim().to_owned(),
                artist: artist.trim().to_owned(),
                source: track.source.clone(),
            };
            self.words = Some(words.clone());
            return Shows::Window(words);
        }
        if session_last && !session_old {
            self.words = None;
            Shows::Session
        } else {
            Shows::Hold
        }
    }

    fn settle(&mut self) {
        self.differ = None;
        self.asked = false;
        self.words = None;
    }

    /// Whether the two differ now.
    #[must_use]
    pub const fn differs(&self) -> bool {
        self.differ.is_some()
    }

    /// The window's own title, where its words are shown.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.words.as_ref()?;
        self.says.as_ref().map(|says| says.title.as_str())
    }

    /// When the two have differed for long enough; `None` once that was
    /// said, or while they agree.
    #[must_use]
    pub fn due(&self) -> Option<Instant> {
        self.differ.filter(|_| !self.asked).map(|at| at + APART)
    }

    /// Whether the two have differed for long enough now: said once for
    /// each difference.
    pub fn doubts(&mut self, now: Instant) -> bool {
        let yes = self.due().is_some_and(|at| at <= now);
        self.asked |= yes;
        yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn track(song: &str) -> Track {
        Track {
            title: song.into(),
            artist: "Mara Ilse".into(),
            source: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into(),
        }
    }

    /// The window's words for a song.
    fn words(song: &str) -> Shows {
        Shows::Window(track(song))
    }

    /// Both on song one for a minute.
    fn on_one() -> (Window, Instant) {
        let begin = Instant::now();
        let mut window = Window::default();
        assert!(window.says(Some("Mara Ilse - one"), begin));
        assert_eq!(window.judge(Some(&track("one")), begin), Shows::Session);
        assert!(!window.differs());
        (window, begin + ms(60_000))
    }

    #[test]
    fn a_title_is_compared_by_the_songs_name() {
        assert!(same_song("Mara Ilse - One", &track("one")));
        assert!(same_song("Mara Ilse, Tom - ONE", &track("One")));
        assert!(same_song(
            "A - B – Live  At Home",
            &track("B - live at home")
        ));
        assert!(same_song("One - Mara Ilse", &track("One")));
        assert!(same_song(
            "Mara Ilse - A very long…",
            &track("A very long name")
        ));
        assert!(!same_song("Mara Ilse - Two", &track("One")));
        assert!(!same_song("Mara Ilse - Someone", &track("One")));
        assert!(!names_a_song("Spotify Premium"));
        assert!(!names_a_song("Advertisement"));
        assert!(!names_a_song(" - "));
        assert!(names_a_song("Mara Ilse - One"));
    }

    #[test]
    fn spotifys_window_is_known_by_its_app() {
        let store = Identity {
            aumid: Some("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into()),
            exe: None,
        };
        let exe = |path: &str| Identity {
            aumid: None,
            exe: Some(path.into()),
        };
        assert!(is_spotifys(&store));
        assert!(is_spotifys(&exe(
            r"C:\Users\kim\AppData\Roaming\Spotify\Spotify.exe"
        )));
        // Not a program that only lies in a folder of that name.
        assert!(!is_spotifys(&exe(r"C:\Spotify\notes.exe")));
    }

    #[test]
    fn the_window_is_right_where_windows_stays_on_an_old_song() {
        let (mut window, at) = on_one();
        assert!(window.says(Some("Mara Ilse - two"), at));
        assert_eq!(window.judge(Some(&track("one")), at), Shows::Hold);
        assert_eq!(window.due(), Some(at + ms(1_000)));
        assert!(!window.doubts(at + ms(900)));
        assert!(window.doubts(at + ms(1_000)));
        assert!(!window.doubts(at + ms(1_100)), "said once");
        assert_eq!(
            window.judge(Some(&track("one")), at + ms(1_000)),
            words("two")
        );
        // The next one needs no second look.
        window.says(Some("Mara Ilse - three"), at + ms(9_000));
        assert_eq!(
            window.judge(Some(&track("one")), at + ms(9_000)),
            words("three")
        );
        // Windows has it, too: with its cover again.
        assert_eq!(
            window.judge(Some(&track("three")), at + ms(20_000)),
            Shows::Session
        );
        assert!(!window.differs());
    }

    #[test]
    fn the_session_may_lag_a_moment_behind_the_window() {
        let (mut window, at) = on_one();
        window.says(Some("Mara Ilse - two"), at);
        assert_eq!(window.judge(Some(&track("one")), at), Shows::Hold);
        assert_eq!(
            window.judge(Some(&track("two")), at + ms(400)),
            Shows::Session
        );
        assert_eq!(window.due(), None);
        // Ten skips: it comes through the songs the window has left, and
        // none of them is shown after a newer one.
        for song in ["three", "four", "five"] {
            window.says(Some(&format!("Mara Ilse - {song}")), at + ms(1_000));
        }
        assert_eq!(
            window.judge(Some(&track("three")), at + ms(1_100)),
            Shows::Hold
        );
        assert_eq!(
            window.judge(Some(&track("four")), at + ms(1_300)),
            Shows::Hold
        );
        assert_eq!(
            window.judge(Some(&track("five")), at + ms(1_500)),
            Shows::Session
        );
    }

    #[test]
    fn the_window_may_lag_behind_the_session() {
        let (mut window, at) = on_one();
        // Windows has the new song first, and the window never follows.
        assert_eq!(window.judge(Some(&track("two")), at), Shows::Session);
        assert!(window.doubts(at + ms(1_000)), "Windows is asked anew");
        for later in [1_000, 5_000, 60_000] {
            assert_eq!(
                window.judge(Some(&track("two")), at + ms(later)),
                Shows::Session
            );
        }
        // Then it does.
        window.says(Some("Mara Ilse - two"), at + ms(70_000));
        assert_eq!(
            window.judge(Some(&track("two")), at + ms(70_000)),
            Shows::Session
        );
        assert!(!window.differs());
    }

    #[test]
    fn a_title_that_names_no_song_counts_for_nothing() {
        for title in [
            None,
            Some("Spotify"),
            Some("Spotify Premium"),
            Some("Advertisement"),
        ] {
            let (mut window, at) = on_one();
            assert!(!window.says(title, at));
            assert_eq!(window.judge(Some(&track("two")), at), Shows::Session);
            assert_eq!(window.due(), None);
        }
    }

    #[test]
    fn a_pause_does_not_bring_the_old_song_back() {
        let (mut window, at) = on_one();
        window.says(Some("Mara Ilse - two"), at);
        window.judge(Some(&track("one")), at);
        window.doubts(at + ms(1_000));
        assert_eq!(
            window.judge(Some(&track("one")), at + ms(1_000)),
            words("two")
        );
        window.says(Some("Spotify Premium"), at + ms(5_000));
        assert_eq!(
            window.judge(Some(&track("one")), at + ms(5_000)),
            words("two")
        );
        // Windows wakes up with another song: that is the newer word.
        assert_eq!(
            window.judge(Some(&track("three")), at + ms(8_000)),
            Shows::Session
        );
    }

    #[test]
    fn back_to_a_song_played_before() {
        let (mut window, at) = on_one();
        window.says(Some("Mara Ilse - two"), at);
        window.judge(Some(&track("two")), at);
        // Previous, long after: Windows first, then the window.
        let at = at + ms(60_000);
        assert_eq!(window.judge(Some(&track("one")), at), Shows::Session);
        window.says(Some("Mara Ilse - one"), at + ms(300));
        assert_eq!(
            window.judge(Some(&track("one")), at + ms(300)),
            Shows::Session
        );
        // And the window first.
        let at = at + ms(60_000);
        window.says(Some("Mara Ilse - two"), at);
        assert_eq!(window.judge(Some(&track("one")), at), Shows::Hold);
        assert_eq!(
            window.judge(Some(&track("two")), at + ms(300)),
            Shows::Session
        );
    }

    #[test]
    fn windows_is_already_stale_when_kaleo_starts() {
        let begin = Instant::now();
        let mut window = Window::default();
        window.says(Some("Mara Ilse - two"), begin);
        assert_eq!(
            window.judge(Some(&track("one")), begin + ms(50)),
            Shows::Session
        );
        assert!(window.doubts(begin + ms(1_050)));
        assert_eq!(
            window.judge(Some(&track("one")), begin + ms(1_050)),
            words("two")
        );
    }

    #[test]
    fn another_players_song_is_no_business_of_spotifys_window() {
        let (mut window, at) = on_one();
        let other = Track {
            source: "chrome".into(),
            ..track("a film")
        };
        assert_eq!(window.judge(Some(&other), at), Shows::Session);
        assert!(!window.differs());
        assert_eq!(window.judge(None, at), Shows::Session);
    }
}
