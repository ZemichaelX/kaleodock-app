//! The cover of the song that is on (KD-420). Spotify gives its own logo
//! first and the song's cover a moment later. The first picture used to
//! stay for the whole song.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::follow::Cover;
use super::{Track, is_spotify};

/// The side a picture is made small to before [`grey_logo`] looks at it.
pub const LOOK: usize = 32;
/// Logos remembered: a player has one or two.
const MOST: usize = 4;

/// The cover on, by its bytes' mark.
#[derive(Debug, Clone)]
struct On {
    track: Track,
    mark: u64,
    /// Grey and white like the player's logo.
    grey: bool,
    cover: Cover,
}

#[derive(Debug, Default)]
pub struct Covers {
    on: Option<On>,
    /// Pictures that look like the logo and once gave way to a song's real
    /// cover: both signs agree on these.
    logos: Vec<u64>,
}

/// A picture's mark: two with the same bytes have the same.
#[must_use]
pub fn mark(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

impl Covers {
    /// A reading's picture for `track`. `looks` says whether it looks like
    /// the player's logo, and is only asked for a new picture of Spotify's.
    /// `more` is whether further readings follow. Returns what the cover is
    /// now, and whether this picture has to be put in place of the last.
    ///
    /// A picture that looks like the logo waits while readings follow. If
    /// nothing has taken its place by the last one, it is shown: plenty of
    /// real covers are grey and white. Not so one that has given way to a
    /// real cover before: that is the logo.
    pub fn take(
        &mut self,
        track: &Track,
        picture: Option<u64>,
        looks: impl FnOnce() -> bool,
        more: bool,
    ) -> (Cover, bool) {
        let same_song = self.on.as_ref().is_some_and(|on| on.track == *track);
        if !same_song {
            self.on = None;
        }
        let Some(mark) = picture else {
            return (self.on.as_ref().map_or(Cover::None, |on| on.cover), false);
        };
        let on = self.on.as_ref();
        if on.is_some_and(|on| on.mark == mark && on.cover == Cover::There) {
            return (Cover::There, false);
        }
        let known = on.filter(|on| on.mark == mark).map(|on| on.grey);
        let new = known.is_none();
        let grey = known.unwrap_or_else(|| is_spotify(&track.source) && looks());
        if let Some(on) = on {
            // The logo never takes a real cover away.
            if grey && !on.grey {
                return (on.cover, false);
            }
            // Learnt only from one that was still waiting: a grey cover
            // that was shown may have been a real one.
            if on.cover == Cover::Logo && !grey && !self.logos.contains(&on.mark) {
                let logo = on.mark;
                self.logos.truncate(MOST - 1);
                self.logos.insert(0, logo);
            }
        }
        let cover = if grey && (more || self.logos.contains(&mark)) {
            Cover::Logo
        } else {
            Cover::There
        };
        self.on = Some(On {
            track: track.clone(),
            mark,
            grey,
            cover,
        });
        (cover, new || cover == Cover::There)
    }
}

/// Whether a picture of [`LOOK`] by [`LOOK`] pixels (blue, green, red) is
/// white on one even grey, as Spotify's logo: no colour at all, the whole
/// edge one middle grey, and a share of white inside.
#[must_use]
pub fn grey_logo(pixels: &[u8]) -> bool {
    let (rows, rest) = pixels.as_chunks::<3>();
    if rows.len() != LOOK * LOOK || !rest.is_empty() {
        return false;
    }
    let plain = |pixel: &[u8; 3]| {
        let (low, high) = pixel.iter().fold((u8::MAX, 0), |(low, high), value| {
            (low.min(*value), high.max(*value))
        });
        high - low <= 10
    };
    if !rows.iter().all(plain) {
        return false;
    }
    let ground = rows[0][1];
    if !(24..=200).contains(&ground) {
        return false;
    }
    let edge = |at: usize| {
        let (x, y) = (at % LOOK, at / LOOK);
        x == 0 || y == 0 || x == LOOK - 1 || y == LOOK - 1
    };
    let even = rows
        .iter()
        .enumerate()
        .filter(|(at, _)| edge(*at))
        .all(|(_, pixel)| pixel[1].abs_diff(ground) <= 6);
    let white = rows.iter().filter(|pixel| pixel[1] >= 225).count();
    let on_ground = rows
        .iter()
        .filter(|pixel| pixel[1].abs_diff(ground) <= 6)
        .count();
    // The rest is the soft line between the two: a photo has far more of it.
    even && white * 20 >= rows.len() && (white + on_ground) * 10 >= rows.len() * 7
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str) -> Track {
        Track {
            title: title.into(),
            artist: "An artist".into(),
            source: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into(),
        }
    }

    const LOGO: u64 = 1;
    const GREY: u64 = 2;

    #[test]
    fn the_first_picture_gives_way_to_the_real_cover() {
        // KD-420: the logo came first and stayed for the whole song.
        let mut covers = Covers::default();
        let one = song("one");
        assert_eq!(covers.take(&one, Some(LOGO), || true, true).0, Cover::Logo);
        assert_eq!(covers.take(&one, Some(LOGO), || true, true).0, Cover::Logo);
        assert_eq!(
            covers.take(&one, Some(10), || false, true),
            (Cover::There, true)
        );
        // Read again: nothing to put.
        assert_eq!(
            covers.take(&one, Some(10), || false, true),
            (Cover::There, false)
        );
        // And another picture for the same song is put in its place.
        assert_eq!(
            covers.take(&one, Some(11), || false, false),
            (Cover::There, true)
        );
    }

    #[test]
    fn a_logo_that_gave_way_once_is_never_shown() {
        let mut covers = Covers::default();
        covers.take(&song("one"), Some(LOGO), || true, true);
        covers.take(&song("one"), Some(10), || false, true);
        // The next song's cover never comes.
        let two = song("two");
        assert_eq!(covers.take(&two, Some(LOGO), || true, true).0, Cover::Logo);
        assert_eq!(covers.take(&two, Some(LOGO), || true, false).0, Cover::Logo);
    }

    #[test]
    fn a_real_grey_and_white_cover_is_shown() {
        // It looks like the logo and nothing takes its place: the two signs
        // disagree, so it is shown, by the last reading at the latest.
        let mut covers = Covers::default();
        let one = song("one");
        assert_eq!(covers.take(&one, Some(GREY), || true, true).0, Cover::Logo);
        assert_eq!(
            covers.take(&one, Some(GREY), || true, false),
            (Cover::There, true)
        );
        // It stays through the next word about the same song.
        assert_eq!(
            covers.take(&one, Some(GREY), || true, true),
            (Cover::There, false)
        );
    }

    #[test]
    fn the_logo_never_takes_a_real_cover_away() {
        let mut covers = Covers::default();
        let one = song("one");
        covers.take(&one, Some(10), || false, true);
        assert_eq!(
            covers.take(&one, Some(LOGO), || true, true),
            (Cover::There, false)
        );
        // Still that cover: nothing to put when it comes again.
        assert_eq!(
            covers.take(&one, Some(10), || false, true),
            (Cover::There, false)
        );
    }

    #[test]
    fn a_grey_cover_that_was_shown_is_never_taken_for_the_logo() {
        let mut covers = Covers::default();
        let one = song("one");
        covers.take(&one, Some(GREY), || true, true);
        assert_eq!(
            covers.take(&one, Some(GREY), || true, false).0,
            Cover::There
        );
        // Replaced later, and on again with another song of that album.
        covers.take(&one, Some(10), || false, false);
        let two = song("two");
        covers.take(&two, Some(GREY), || true, true);
        assert_eq!(
            covers.take(&two, Some(GREY), || true, false).0,
            Cover::There
        );
    }

    #[test]
    fn only_spotify_has_that_logo() {
        let mut covers = Covers::default();
        let track = Track {
            source: "chrome".into(),
            ..song("one")
        };
        assert_eq!(
            covers.take(&track, Some(GREY), || true, true),
            (Cover::There, true)
        );
    }

    #[test]
    fn a_cover_never_goes_over_to_the_next_song() {
        let mut covers = Covers::default();
        covers.take(&song("one"), Some(10), || false, false);
        assert_eq!(
            covers.take(&song("two"), None, || false, true),
            (Cover::None, false)
        );
        // Nor is it lost where one reading of the same song has none.
        covers.take(&song("two"), Some(11), || false, true);
        assert_eq!(
            covers.take(&song("two"), None, || false, true),
            (Cover::There, false)
        );
    }

    /// `LOOK` by `LOOK`, by each pixel's place.
    fn picture(pixel: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..LOOK * LOOK)
            .flat_map(|at| pixel(at % LOOK, at / LOOK))
            .collect()
    }
    const fn in_the_middle(x: usize, y: usize) -> bool {
        x.abs_diff(LOOK / 2).pow(2) + y.abs_diff(LOOK / 2).pow(2) < 100
    }

    #[test]
    fn white_on_one_even_grey_looks_like_the_logo() {
        assert!(grey_logo(&picture(|x, y| {
            if in_the_middle(x, y) {
                [255; 3]
            } else {
                [83; 3]
            }
        })));
    }

    #[test]
    #[expect(clippy::cast_possible_truncation, reason = "small numbers")]
    fn other_covers_do_not() {
        // A colour, even a dull one.
        assert!(!grey_logo(&picture(|x, y| {
            if in_the_middle(x, y) {
                [255; 3]
            } else {
                [83, 83, 110]
            }
        })));
        // A black and white photo: greys everywhere.
        assert!(!grey_logo(&picture(|x, y| [(x * 7 + y) as u8; 3])));
        // White on black, black on white, one grey alone.
        assert!(!grey_logo(&picture(|x, y| {
            if in_the_middle(x, y) {
                [255; 3]
            } else {
                [0; 3]
            }
        })));
        assert!(!grey_logo(&picture(|x, y| {
            if in_the_middle(x, y) {
                [0; 3]
            } else {
                [255; 3]
            }
        })));
        assert!(!grey_logo(&picture(|_, _| [83; 3])));
        assert!(!grey_logo(&[]));
    }
}
