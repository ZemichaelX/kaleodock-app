//! Now playing (Figma 62:1548): what plays in the app Windows calls
//! current, from Windows' media session, on a thread of its own. The thread
//! starts with the first Now playing widget and then only wakes when
//! Windows says something changed (a track, play or pause, a seek, another
//! app): no polling. The widget moves the progress bar between reports.
//!
//! No question to Windows waits without a limit (`win::media`, KD-217), so
//! one player that hangs costs its own song and nothing else. If Windows
//! has no media session to give at start, it is asked again: after 5 s,
//! 30 s and 2 min, and from then on only when something wants the music,
//! at most once a minute (`kaleo_core::media::asks_again`).

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

#[cfg(feature = "bench")]
use kaleo_core::media::Word;
use kaleo_core::media::{Playing, Tell, Track, ask_again_after, asks_again, source_label};
use kaleo_core::moments::{Heard, Press, Pressed};
use kaleo_core::win::apps::shell;
use kaleo_core::win::media::Media;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::apps::base64;
use crate::ipc::{NowPlayingChanged, NowPlayingView};

/// The app's icon beside the artist, made at twice its largest size (20).
const ICON_PX: u32 = 40;
/// Covers read for one track before giving up: apps often send the cover
/// a moment after the title.
const ART_TRIES: u8 = 3;
/// How long a read waits for the thread's first reading.
const FIRST_READ: Duration = Duration::from_secs(2);
/// Reports closer together than this are read once.
const SETTLE: Duration = Duration::from_millis(40);

enum Command {
    /// Windows said something changed.
    Wake,
    Toggle,
    Next,
    Previous,
    Read(SyncSender<Option<NowPlayingView>>),
    /// Which player is current and whether it plays, for a call's pause.
    Heard(SyncSender<Heard>),
    /// A pause or a play for one player, by its app's id, and what came
    /// of it.
    Press(String, Press, SyncSender<Pressed>),
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static THREAD: OnceLock<Sender<Command>> = OnceLock::new();

/// The app, to tell the widgets window about changes.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

fn send(command: Command) -> bool {
    let thread = THREAD.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let wake = tx.clone();
        if let Err(err) = std::thread::Builder::new()
            .name("now playing".into())
            .spawn(move || run(&rx, wake))
        {
            warn!(%err, "now playing: no thread");
        }
        tx
    });
    thread.send(command).is_ok()
}

/// What is playing now, `None` for nothing. The first call starts the
/// thread and waits for its first reading.
pub fn read() -> Option<NowPlayingView> {
    let (reply, answer) = mpsc::sync_channel(1);
    if !send(Command::Read(reply)) {
        return None;
    }
    answer.recv_timeout(FIRST_READ).ok().flatten()
}

/// The current player and whether it plays; no player at all when
/// Windows names none. The first call starts the thread.
pub fn heard() -> Heard {
    let (reply, answer) = mpsc::sync_channel(1);
    if !send(Command::Heard(reply)) {
        return Heard::default();
    }
    answer.recv_timeout(FIRST_READ).unwrap_or_default()
}

/// Pauses the player `source` or plays it again, for a call: only if that
/// would change something (KD-223). Says what came of it; where the
/// thread is still busy with it after [`FIRST_READ`], that no answer came
/// in time, since the press may still go out.
pub fn press(source: &str, press: Press) -> Pressed {
    let (reply, answer) = mpsc::sync_channel(1);
    if !send(Command::Press(source.to_owned(), press, reply)) {
        return Pressed::NotSent;
    }
    answer.recv_timeout(FIRST_READ).unwrap_or(Pressed::NoAnswer)
}

pub fn toggle() {
    send(Command::Toggle);
}

pub fn next() {
    send(Command::Next);
}

pub fn previous() {
    send(Command::Previous);
}

/// The thread's own state.
#[derive(Default)]
struct Reader {
    view: Option<NowPlayingView>,
    /// The current player, by its app's id, and whether it plays.
    heard: Heard,
    /// The cover, for this track, and how many times it was tried.
    art: Option<(Track, Option<String>, u8)>,
    /// Each source app's icon, read once.
    icons: Vec<(String, Option<String>)>,
}

fn run(commands: &Receiver<Command>, wake: Sender<Command>) {
    // SAFETY: plain call, once, on this thread's start; WinRT's waits want
    // a multithreaded apartment.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let wake: Tell = Arc::new(move |word| {
        #[cfg(feature = "bench")]
        if word == Word::Song && crate::bench::song_word_missing() {
            info!("bench: Windows' word about the song is dropped");
            return;
        }
        #[cfg(not(feature = "bench"))]
        let _ = word;
        let _ = wake.send(Command::Wake);
    });
    let start = || {
        Media::new(&wake)
            .inspect_err(|err| warn!(%err, "now playing: Windows' media session is not available"))
            .ok()
    };
    let mut media = start();
    info!(available = media.is_some(), "now playing: started");
    // The first question, how often it was put, and when last (KD-217:
    // it was put once, and a failure there lasted until Kaleo restarted).
    let mut asked = 1;
    let mut last = Instant::now();
    let mut reader = Reader::default();
    reader.refresh(media.as_ref());
    loop {
        // Without the media session, a clock for the next timed try; with
        // it, or once those are used up, nothing but Windows' own word.
        let wait = media
            .is_none()
            .then(|| ask_again_after(asked))
            .flatten()
            .map(|after| after.saturating_sub(last.elapsed()));
        let command = match wait {
            Some(wait) => match commands.recv_timeout(wait) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match commands.recv() {
                Ok(command) => Some(command),
                Err(_) => return,
            },
        };
        // A command other than Windows' own wake is someone wanting the
        // music.
        let wanted = !matches!(command, None | Some(Command::Wake));
        if media.is_none() && asks_again(asked, last.elapsed(), wanted) {
            media = start();
            asked += 1;
            last = Instant::now();
            info!(
                available = media.is_some(),
                asked, "now playing: asked Windows for its media session again"
            );
            if media.is_some() {
                reader.refresh(media.as_ref());
            }
        }
        let Some(command) = command else {
            continue;
        };
        match command {
            Command::Wake => {
                // Apps report in bursts (title, cover, timeline): read once.
                std::thread::sleep(SETTLE);
                let mut later = Vec::new();
                loop {
                    match commands.try_recv() {
                        Ok(Command::Wake) => {}
                        Ok(other) => later.push(other),
                        Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                    }
                }
                if let Some(media) = &media {
                    media.follow();
                }
                reader.refresh(media.as_ref());
                for command in later {
                    reader.handle(command, media.as_ref());
                }
            }
            other => reader.handle(other, media.as_ref()),
        }
    }
}

impl Reader {
    fn handle(&self, command: Command, media: Option<&Media>) {
        match (command, media) {
            (Command::Read(reply), _) => {
                let _ = reply.send(self.view.clone());
            }
            (Command::Heard(reply), _) => {
                let _ = reply.send(self.heard.clone());
            }
            (Command::Press(source, press, reply), media) => {
                let pressed = media.map_or(Pressed::NotSent, |media| media.press(&source, press));
                let _ = reply.send(pressed);
            }
            (Command::Toggle, Some(media)) => media.toggle(),
            (Command::Next, Some(media)) => media.next(),
            (Command::Previous, Some(media)) => media.previous(),
            _ => {}
        }
    }

    /// Reads again and tells the widgets when anything changed.
    fn refresh(&mut self, media: Option<&Media>) {
        let now = media.and_then(Media::now);
        let heard = now.as_ref().map_or_else(Heard::default, |playing| Heard {
            source: playing.track.source.clone(),
            playing: playing.playing,
        });
        let view = now.map(|playing| {
            let art = self.art(media, &playing.track);
            let icon = self.icon(&playing.track.source);
            view_of(&playing, art, icon)
        });
        if view == self.view && heard == self.heard {
            return;
        }
        debug!(
            playing = view.as_ref().map(|view| view.playing),
            "now playing: changed"
        );
        self.view.clone_from(&view);
        crate::local::played::hear(view.as_ref());
        self.heard.clone_from(&heard);
        crate::moments::music_changed(heard);
        if let Some(app) = APP.get() {
            // The desktop widgets, the tile of one pinned to the dock, and
            // the Island.
            for label in [
                crate::widgets::LABEL,
                crate::dock::LABEL,
                crate::island::LABEL,
            ] {
                if let Err(err) = NowPlayingChanged(view.clone()).emit_to(app, label) {
                    warn!(%err, label, "now playing: a window was not told");
                }
            }
        }
    }

    fn art(&mut self, media: Option<&Media>, track: &Track) -> Option<String> {
        if let Some((known, art, tries)) = &mut self.art
            && known == track
        {
            if art.is_none() && *tries < ART_TRIES {
                *tries += 1;
                *art = media
                    .and_then(Media::art)
                    .map(|(bytes, kind)| data_url(&kind, &bytes));
            }
            return art.clone();
        }
        let art = media
            .and_then(Media::art)
            .map(|(bytes, kind)| data_url(&kind, &bytes));
        self.art = Some((track.clone(), art.clone(), 1));
        art
    }

    fn icon(&mut self, source: &str) -> Option<String> {
        if let Some((_, icon)) = self.icons.iter().find(|(known, _)| known == source) {
            return icon.clone();
        }
        let icon = shell::icon_png(&[format!("shell:AppsFolder\\{source}")], ICON_PX)
            .map(|png| data_url("image/png", &png));
        self.icons.push((source.to_owned(), icon.clone()));
        icon
    }
}

fn data_url(kind: &str, bytes: &[u8]) -> String {
    format!("data:{kind};base64,{}", base64(bytes))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "times well inside f64's whole numbers"
)]
fn view_of(playing: &Playing, art: Option<String>, icon: Option<String>) -> NowPlayingView {
    NowPlayingView {
        title: playing.track.title.clone(),
        artist: playing.track.artist.clone(),
        app: source_label(&playing.track.source),
        app_icon: icon,
        art,
        playing: playing.playing,
        controls: crate::ipc::MediaButtons {
            previous: playing.controls.previous,
            next: playing.controls.next,
            toggle: playing.controls.toggle,
        },
        position_ms: playing.position_ms as f64,
        duration_ms: playing.duration_ms as f64,
        sampled_ms: playing.sampled_ms as f64,
    }
}
