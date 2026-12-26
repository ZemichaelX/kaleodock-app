//! Windows' media session (`Windows.Media.Control`): what is playing in
//! the app Windows calls current, its cover, and play, pause and skip. The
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
    ANSWER_WITHIN, Controls, Playing, SILENT_FOR, Tell, Track, Word, answered_within, span_ms,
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
    /// The current session and its three watches.
    current: Mutex<Option<Watched>>,
    /// The player that gave no answer, and when: not asked again until
    /// [`SILENT_FOR`] has gone by.
    silent: Mutex<Option<(String, Instant)>>,
}

struct Watched {
    session: Session,
    tokens: [i64; 3],
}

impl Drop for Watched {
    fn drop(&mut self) {
        let [media, playback, timeline] = self.tokens;
        let _ = self.session.RemoveMediaPropertiesChanged(media);
        let _ = self.session.RemovePlaybackInfoChanged(playback);
        let _ = self.session.RemoveTimelinePropertiesChanged(timeline);
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        if let Ok(mut current) = self.current.lock() {
            current.take();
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
            current: Mutex::new(None),
            silent: Mutex::new(None),
        };
        media.follow();
        Ok(media)
    }

    /// Watches the session Windows calls current now, if it changed.
    pub fn follow(&self) {
        let now = self.manager.GetCurrentSession().ok();
        let Ok(mut current) = self.current.lock() else {
            return;
        };
        let same = match (&now, current.as_ref()) {
            (Some(now), Some(watched)) => *now == watched.session,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        *current = now.and_then(|session| self.watch(session));
    }

    fn watch(&self, session: Session) -> Option<Watched> {
        let changed = Tell::clone(&self.tell);
        let media = session
            .MediaPropertiesChanged(
                &TypedEventHandler::<Session, MediaPropertiesChangedEventArgs>::new(move |_, _| {
                    changed(Word::Song);
                    Ok(())
                }),
            )
            .ok()?;
        let changed = Tell::clone(&self.tell);
        let playback = session
            .PlaybackInfoChanged(
                &TypedEventHandler::<Session, PlaybackInfoChangedEventArgs>::new(move |_, _| {
                    changed(Word::Playback);
                    Ok(())
                }),
            )
            .ok()?;
        let changed = Tell::clone(&self.tell);
        let timeline = session
            .TimelinePropertiesChanged(&TypedEventHandler::<
                Session,
                TimelinePropertiesChangedEventArgs,
            >::new(move |_, _| {
                changed(Word::Position);
                Ok(())
            }))
            .ok()?;
        Some(Watched {
            session,
            tokens: [media, playback, timeline],
        })
    }

    fn session(&self) -> Option<Session> {
        self.current
            .lock()
            .ok()?
            .as_ref()
            .map(|watched| watched.session.clone())
    }

    /// What the player says about its song. A player that gives no answer
    /// is left alone for [`SILENT_FOR`], so that each of its reports
    /// doesn't cost another wait: its song is missing meanwhile.
    fn properties(&self, session: &Session) -> Option<Properties> {
        let source = session
            .SourceAppUserModelId()
            .map(|text| text.to_string())
            .unwrap_or_default();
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

    /// The same watches on a manager Windows gives anew, for when what this
    /// one says looks stale (KD-420). A player that gave no answer stays
    /// left alone.
    pub fn anew(&self) -> Result<Self> {
        let media = Self::new(&self.tell)?;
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
