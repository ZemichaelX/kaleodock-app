//! Windows' media session (`Windows.Media.Control`): what is playing in
//! the app Windows calls current, or in the one that plays where that one is
//! paused, its cover, and play, pause and skip. The
//! same source as the media card in Windows' own quick settings; no admin
//! rights and nothing online.
//!
//! Windows calls back on its own threads; the callbacks only call their
//! [`Tell`], and the owner reads again on its thread. Dropped: no more
//! callbacks.
//!
//! Every question waits [`ANSWER_WITHIN`] at most ([`within`], KD-217). A
//! player whose answer doesn't come is left alone for [`SILENT_FOR`]: its
//! song is missing, and the thread goes on to the next question.

use std::sync::Mutex;
use std::time::Instant;

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
    GlobalSystemMediaTransportControlsSessionPlaybackControls as Buttons,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    GlobalSystemMediaTransportControlsSessionTimelineProperties as Timeline,
    MediaPropertiesChangedEventArgs, PlaybackInfoChangedEventArgs, SessionsChangedEventArgs,
    TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::ERROR_TIMEOUT;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat24bppBGR, IWICImagingFactory,
    WICBitmapInterpolationModeFant, WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, Result, RuntimeType};
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};

use crate::media::cover::LOOK;
use crate::media::{
    ANSWER_WITHIN, BETWEEN, Controls, Player, Playing, SILENT_FOR, Tell, Track, Word,
    answered_within, shown, span_ms,
};
use crate::moments::{Press, Pressed, Stands, sends};
use crate::outside;
use crate::recycle_bin::unix_ms;

/// The largest cover read, in bytes; a bigger one is left out.
const MOST_ART: u64 = 4 * 1024 * 1024;

/// A cover: its bytes and their type.
pub type Picture = (Vec<u8>, String);

/// What a question to Windows came to.
enum Answer<T> {
    Got(T),
    /// Windows said no, and why.
    Failed(Error),
    /// Nothing came in [`ANSWER_WITHIN`].
    None,
}

impl<T> Answer<T> {
    fn got(self) -> Option<T> {
        match self {
            Self::Got(answer) => Some(answer),
            Self::Failed(_) | Self::None => None,
        }
    }
}

/// Waits for Windows' answer, [`ANSWER_WITHIN`] at most, and withdraws
/// the question if none came. No wait here is without a limit: one that
/// hung stopped the widget, the Island, the sleep timer and the call's
/// pause until Kaleo started again (KD-217).
fn within<T: RuntimeType + 'static>(asked: Result<IAsyncOperation<T>>) -> Answer<T> {
    let asked = match asked {
        Ok(asked) => asked,
        Err(err) => return Answer::Failed(err),
    };
    let answered = answered_within(ANSWER_WITHIN, |done| {
        asked
            .SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
                done();
                Ok(())
            }))
            .is_ok()
    });
    if answered {
        asked.GetResults().map_or_else(Answer::Failed, Answer::Got)
    } else {
        let _ = asked.Cancel();
        Answer::None
    }
}

/// The media sessions, watched.
pub struct Media {
    manager: Manager,
    tell: Tell,
    tokens: (i64, i64),
    /// The players watched, and which of them is shown.
    players: Mutex<Players>,
    /// The player that gave no answer, and when: not asked again until
    /// [`SILENT_FOR`] has gone by.
    silent: Mutex<Option<(String, Instant)>>,
}

#[derive(Default)]
struct Players {
    watched: Vec<Watched>,
    shown: Option<Session>,
    /// Since when the one shown says it opens or changes.
    between: Option<Instant>,
}

/// A player and its watches: of the one that is shown the song, play and
/// pause, and the position; of the others only play and pause, to hear
/// which one plays.
struct Watched {
    session: Session,
    shown: bool,
    playback: i64,
    song: Option<i64>,
    position: Option<i64>,
}

impl Drop for Watched {
    fn drop(&mut self) {
        let _ = self.session.RemovePlaybackInfoChanged(self.playback);
        if let Some(song) = self.song {
            let _ = self.session.RemoveMediaPropertiesChanged(song);
        }
        if let Some(position) = self.position {
            let _ = self.session.RemoveTimelinePropertiesChanged(position);
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        if let Ok(mut players) = self.players.lock() {
            players.watched.clear();
        }
        let _ = self.manager.RemoveCurrentSessionChanged(self.tokens.0);
        let _ = self.manager.RemoveSessionsChanged(self.tokens.1);
    }
}

impl Media {
    /// Starts watching. Blocks while Windows answers (a few milliseconds,
    /// [`ANSWER_WITHIN`] at most): call it on the owner's thread, which
    /// needs COM.
    pub fn new(tell: &Tell) -> Result<Self> {
        let manager = match within(Manager::RequestAsync()) {
            Answer::Got(manager) => manager,
            Answer::Failed(err) => return Err(err),
            Answer::None => return Err(Error::from_hresult(ERROR_TIMEOUT.to_hresult())),
        };
        let changed = Tell::clone(tell);
        let current = manager.CurrentSessionChanged(&TypedEventHandler::<
            Manager,
            CurrentSessionChangedEventArgs,
        >::new(move |_, _| {
            changed(Word::Current);
            Ok(())
        }))?;
        let changed = Tell::clone(tell);
        let sessions = manager.SessionsChanged(&TypedEventHandler::<
            Manager,
            SessionsChangedEventArgs,
        >::new(move |_, _| {
            changed(Word::Players);
            Ok(())
        }))?;
        let media = Self {
            manager,
            tell: Tell::clone(tell),
            tokens: (current, sessions),
            players: Mutex::default(),
            silent: Mutex::new(None),
        };
        media.follow();
        Ok(media)
    }

    /// Watches the players Windows has now, and picks the one to show
    /// ([`shown`]). Says whether that is another one than before.
    pub fn follow(&self) -> bool {
        let current = self.manager.GetCurrentSession().ok();
        let mut sessions: Vec<Session> = self
            .manager
            .GetSessions()
            .map(|sessions| sessions.into_iter().collect())
            .unwrap_or_default();
        if let Some(current) = &current
            && !sessions.contains(current)
        {
            sessions.push(current.clone());
        }
        let Ok(mut players) = self.players.lock() else {
            return false;
        };
        let stands: Vec<Player> = sessions
            .iter()
            .map(|session| {
                let status = status_of(session);
                Player {
                    playing: status == Some(Status::Playing),
                    between: matches!(status, Some(Status::Changing | Status::Opened)),
                    current: current.as_ref() == Some(session),
                }
            })
            .collect();
        let last = players.shown.as_ref().and_then(|shown| {
            // A new session of the same app takes the old one's place.
            sessions
                .iter()
                .position(|session| session == shown)
                .or_else(|| {
                    let source = source_of(shown);
                    sessions
                        .iter()
                        .position(|session| source_of(session) == source)
                })
        });
        let now = Instant::now();
        players.between = last
            .filter(|at| stands[*at].between)
            .map(|_| players.between.unwrap_or(now));
        let patient = players.between.is_some_and(|since| now < since + BETWEEN);
        let at = shown(&stands, last, patient);
        if at != last {
            players.between = None;
        }
        let mut before = std::mem::take(&mut players.watched);
        for (index, session) in sessions.iter().enumerate() {
            let shown = Some(index) == at;
            let watched = before
                .iter()
                .position(|old| old.session == *session && old.shown == shown)
                .map(|old| before.swap_remove(old))
                .or_else(|| self.watch(session.clone(), shown));
            players.watched.extend(watched);
        }
        let now = at.map(|at| sessions.swap_remove(at));
        let another = now != players.shown;
        players.shown = now;
        another
    }

    /// When the players have to be looked at again without a word from
    /// Windows: the one shown says for too long that it opens or changes.
    /// `None` for no need, and once that was done.
    #[must_use]
    pub fn again(&self, now: Instant) -> Option<Instant> {
        let since = self.players.lock().ok()?.between?;
        Some(since + BETWEEN).filter(|at| *at > now)
    }

    fn watch(&self, session: Session, shown: bool) -> Option<Watched> {
        let changed = Tell::clone(&self.tell);
        let playback = session
            .PlaybackInfoChanged(
                &TypedEventHandler::<Session, PlaybackInfoChangedEventArgs>::new(move |_, _| {
                    changed(Word::Playback);
                    Ok(())
                }),
            )
            .ok()?;
        let mut watched = Watched {
            session,
            shown,
            playback,
            song: None,
            position: None,
        };
        if !shown {
            return Some(watched);
        }
        let changed = Tell::clone(&self.tell);
        watched.song = watched
            .session
            .MediaPropertiesChanged(
                &TypedEventHandler::<Session, MediaPropertiesChangedEventArgs>::new(move |_, _| {
                    changed(Word::Song);
                    Ok(())
                }),
            )
            .ok();
        let changed = Tell::clone(&self.tell);
        watched.position = watched
            .session
            .TimelinePropertiesChanged(&TypedEventHandler::<
                Session,
                TimelinePropertiesChangedEventArgs,
            >::new(move |_, _| {
                changed(Word::Position);
                Ok(())
            }))
            .ok();
        Some(watched)
    }

    /// The player that is shown.
    fn session(&self) -> Option<Session> {
        self.players.lock().ok()?.shown.clone()
    }

    /// What the player says about its song. A player that gives no answer
    /// is left alone for [`SILENT_FOR`], so that each of its reports
    /// doesn't cost another wait: its song is missing meanwhile.
    fn properties(&self, session: &Session) -> Option<Properties> {
        let source = source_of(session);
        let mut silent = self.silent.lock().ok()?;
        if let Some((player, since)) = silent.as_ref()
            && *player == source
            && since.elapsed() < SILENT_FOR
        {
            return None;
        }
        match within(session.TryGetMediaPropertiesAsync()) {
            Answer::Got(properties) => {
                *silent = None;
                Some(properties)
            }
            Answer::Failed(_) => None,
            Answer::None => {
                tracing::warn!(
                    "now playing: this player gave no answer about its song; left alone for a while"
                );
                *silent = Some((source, Instant::now()));
                None
            }
        }
    }

    /// What is playing now, and with `cover` the song's cover as well: its
    /// bytes and their type ("image/png"). Both from one answer, so a cover
    /// is never another song's. `None` when no app reports anything.
    #[must_use]
    pub fn read(&self, cover: bool) -> Option<(Playing, Option<Picture>)> {
        let session = self.session()?;
        let properties = self.properties(&session)?;
        let playing = playing(&session, &properties)?;
        let picture = if cover { picture(&properties) } else { None };
        Some((playing, picture))
    }

    /// How many players Windows has, for the log.
    #[must_use]
    pub fn players(&self) -> u32 {
        self.manager
            .GetSessions()
            .and_then(|players| players.Size())
            .unwrap_or(0)
    }

    /// Moves the song that is shown to `ms`. False where the player doesn't
    /// take it.
    pub fn seek(&self, ms: u64) -> bool {
        let ticks = i64::try_from(ms.saturating_mul(10_000)).unwrap_or(i64::MAX);
        self.session().is_some_and(|session| {
            within(session.TryChangePlaybackPositionAsync(ticks))
                .got()
                .unwrap_or(false)
        })
    }

    /// The same watches on a manager Windows gives anew, for when what this
    /// one says looks stale (KD-420). A player that gave no answer stays
    /// left alone.
    pub fn anew(&self) -> Result<Self> {
        let media = Self::new(&self.tell)?;
        // The one shown stays the one shown, where nothing plays now.
        let last = self.session();
        if let Ok(mut players) = media.players.lock() {
            players.shown = last;
        }
        media.follow();
        if let (Ok(mut to), Ok(from)) = (media.silent.lock(), self.silent.lock()) {
            to.clone_from(&from);
        }
        Ok(media)
    }

    /// The session of the app `source` (Windows' id for it), wherever it
    /// stands among the players: not only the one Windows calls current.
    fn session_of(&self, source: &str) -> Option<Session> {
        self.manager
            .GetSessions()
            .ok()?
            .into_iter()
            .find(|session| session.SourceAppUserModelId().is_ok_and(|id| id == source))
    }

    /// Pauses the player `source`, or plays it again, for a call (KD-223).
    /// Never the toggle, and only where the press would change something:
    /// a pause to a player that plays, a play to one that is paused
    /// ([`sends`]). Says what came of it.
    pub fn press(&self, source: &str, press: Press) -> Pressed {
        let Some(session) = self.session_of(source) else {
            return Pressed::NotSent;
        };
        let stands = match session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
        {
            Ok(Status::Playing) => Stands::Playing,
            Ok(Status::Paused) => Stands::Paused,
            _ => Stands::Other,
        };
        if !sends(press, stands) {
            return Pressed::NotSent;
        }
        let sent = match press {
            Press::Pause => session.TryPauseAsync(),
            Press::Play => session.TryPlayAsync(),
        };
        // No answer in time is its own answer: the player may still act
        // on the press a moment later (round 2B).
        match within(sent) {
            Answer::Got(true) => Pressed::Sent,
            Answer::Got(false) | Answer::Failed(_) => Pressed::NotSent,
            Answer::None => Pressed::NoAnswer,
        }
    }

    /// Play or pause.
    pub fn toggle(&self) {
        if let Some(session) = self.session() {
            let _ = within(session.TryTogglePlayPauseAsync());
        }
    }

    /// The next song, or the one before (`back`). False only where the
    /// player says it didn't take it: without an answer in time it may
    /// still do it.
    pub fn skip(&self, back: bool) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        let sent = if back {
            session.TrySkipPreviousAsync()
        } else {
            session.TrySkipNextAsync()
        };
        !matches!(within(sent), Answer::Got(false) | Answer::Failed(_))
    }
}

/// The player's id with Windows.
fn source_of(session: &Session) -> String {
    session
        .SourceAppUserModelId()
        .map(|text| text.to_string())
        .unwrap_or_default()
}

fn status_of(session: &Session) -> Option<Status> {
    session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .ok()
}

/// What a player says of its song.
fn playing(session: &Session, properties: &Properties) -> Option<Playing> {
    let title = properties
        .Title()
        .map(|text| outside::words(text.to_string()))
        .unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    let artist = properties
        .Artist()
        .map(|text| outside::words(text.to_string()))
        .unwrap_or_default();
    let source = session
        .SourceAppUserModelId()
        .map(|text| text.to_string())
        .unwrap_or_default();
    let info = session.GetPlaybackInfo().ok();
    let controls = info.as_ref().and_then(|info| info.Controls().ok());
    let enabled = |read: fn(&Buttons) -> Result<bool>| {
        controls
            .as_ref()
            .is_some_and(|controls| read(controls).unwrap_or(false))
    };
    let timeline = session.GetTimelineProperties().ok();
    let span = |read: fn(&Timeline) -> Result<TimeSpan>| {
        timeline
            .as_ref()
            .and_then(|timeline| read(timeline).ok())
            .map_or(0, |span| span_ms(span.Duration))
    };
    let start = span(Timeline::StartTime);
    let end = span(Timeline::EndTime);
    let position = span(Timeline::Position);
    let sampled = timeline
        .as_ref()
        .and_then(|timeline| timeline.LastUpdatedTime().ok())
        .map_or(0, |time| {
            unix_ms(u64::try_from(time.UniversalTime).unwrap_or(0))
        });
    Some(Playing {
        track: Track {
            title,
            artist,
            source,
        },
        playing: info
            .as_ref()
            .and_then(|info| info.PlaybackStatus().ok())
            .is_some_and(|status| status == Status::Playing),
        controls: Controls {
            previous: enabled(Buttons::IsPreviousEnabled),
            next: enabled(Buttons::IsNextEnabled),
            toggle: enabled(Buttons::IsPlayPauseToggleEnabled)
                || enabled(Buttons::IsPlayEnabled)
                || enabled(Buttons::IsPauseEnabled),
        },
        position_ms: position.saturating_sub(start),
        duration_ms: end.saturating_sub(start),
        sampled_ms: sampled,
    })
}

/// The song's cover as the player gives it now.
fn picture(properties: &Properties) -> Option<Picture> {
    let stream = within(properties.Thumbnail().ok()?.OpenReadAsync()).got()?;
    let size = stream
        .Size()
        .ok()
        .filter(|size| (1..=MOST_ART).contains(size))?;
    let kind = stream
        .ContentType()
        .map(|text| text.to_string())
        .unwrap_or_default();
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let count = u32::try_from(size).ok()?;
    let loaded = within(reader.LoadAsync(count)).got()?;
    let mut bytes = vec![0; usize::try_from(loaded).ok()?];
    reader.ReadBytes(&mut bytes).ok()?;
    let kind = if kind.starts_with("image/") {
        kind
    } else {
        sniff(&bytes).to_owned()
    };
    Some((bytes, kind))
}

/// A picture made as small as [`grey_logo`](crate::media::cover::grey_logo)
/// takes it; `None` for one Windows can't read. For a thread with COM.
#[must_use]
pub fn small(bytes: &[u8]) -> Option<Vec<u8>> {
    let side = u32::try_from(LOOK).ok()?;
    // SAFETY: plain creation on a thread with COM.
    let factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
    // SAFETY: the stream copies the slice.
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }?;
    // SAFETY: a live stream, which the decoder holds.
    let decoder = unsafe {
        factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
    }
    .ok()?;
    // SAFETY: the first frame of a live decoder.
    let frame = unsafe { decoder.GetFrame(0) }.ok()?;
    // SAFETY: a plain call on a live factory.
    let scaler = unsafe { factory.CreateBitmapScaler() }.ok()?;
    // SAFETY: a live source, which the scaler holds.
    unsafe { scaler.Initialize(&frame, side, side, WICBitmapInterpolationModeFant) }.ok()?;
    // SAFETY: a static format and a live source.
    let plain = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat24bppBGR, &scaler) }.ok()?;
    let mut pixels = vec![0; LOOK * LOOK * 3];
    // SAFETY: all of it, into a buffer of `side` rows of `side * 3` bytes
    // that outlives the call.
    unsafe { plain.CopyPixels(std::ptr::null(), side * 3, &mut pixels) }.ok()?;
    Some(pixels)
}

/// An image's type from its first bytes, for apps that don't say.
fn sniff(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        "image/jpeg"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::cover::grey_logo;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    /// A picture file of 300 by 300.
    fn file(pixel: impl Fn(i64, i64) -> [u8; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 300, 300);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let pixels: Vec<u8> = (0..300)
            .flat_map(|y| (0..300).map(move |x| (x, y)))
            .flat_map(|(x, y)| pixel(x, y))
            .collect();
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&pixels);
        }
        out
    }

    #[test]
    fn windows_makes_a_cover_small_enough_to_look_at() {
        // SAFETY: plain call on the test's own thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let logo = file(|x, y| {
            if (x - 150).pow(2) + (y - 150).pow(2) < 90 * 90 {
                [255; 3]
            } else {
                [83; 3]
            }
        });
        assert!(small(&logo).is_some_and(|pixels| grey_logo(&pixels)));
        let cover = file(|x, _| if x < 150 { [200, 30, 40] } else { [83; 3] });
        assert!(small(&cover).is_some_and(|pixels| !grey_logo(&pixels)));
        assert_eq!(small(b"no picture"), None);
    }
}
