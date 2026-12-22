//! What the Now playing widget shows, worked out from what Windows' media
//! session reports (the "Now playing" every app that plays sound can
//! publish: Spotify, browsers, Media Player).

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
}
