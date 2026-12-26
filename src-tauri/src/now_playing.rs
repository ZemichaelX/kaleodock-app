//! Now playing (Figma 62:1548): what plays in the app Windows calls
//! current, or in another that plays while that one is paused, from Windows' media session, on a thread of its own. The thread
//! starts with the first Now playing widget and then only wakes when
//! Windows says something changed (a track, play or pause, a seek, another
//! app): no polling. The widget moves the progress bar between reports.
//!
//! One reading for a word is not enough (KD-420): the song can come after
//! the word, the word can stay out, and what Windows handed out once can go
//! stale. So each word about the song and each Next of ours is followed by
//! a few more readings until the song is settled, and where the signs say
//! that what we hold is old, Windows is asked for its players anew
//! (`kaleo_core::media::follow`). Spotify's window is called after the song
//! it plays; where Windows stays on another, the window is believed
//! (`kaleo_core::media::window`). The log says each of these, never with a
//! title, an artist or a player's name.
//!
//! No question to Windows waits without a limit (`win::media`, KD-217), so
//! one player that hangs costs its own song and nothing else. If Windows
//! has no media session to give at start, it is asked again: after 5 s,
//! 30 s and 2 min, and from then on only when something wants the music,
//! at most once a minute (`kaleo_core::media::asks_again`).

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kaleo_core::apps::Identity;
use kaleo_core::media::cover::{Covers, grey_logo, mark};
use kaleo_core::media::follow::{Cover, Do, Follow, Why};
use kaleo_core::media::window::{Shows, Window, is_spotifys, names_a_song, same_song};
use kaleo_core::media::{Playing, Tell, Track, Word, ask_again_after, asks_again, source_label};
use kaleo_core::moments::{Heard, Press, Pressed};
use kaleo_core::win::apps::shell;
use kaleo_core::win::media::{Media, Picture, small};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::apps::base64;
use crate::ipc::{NowPlayingChanged, NowPlayingView};

/// The app's icon beside the artist, made at twice its largest size (20).
const ICON_PX: u32 = 40;
/// How long a read waits for the thread's first reading.
const FIRST_READ: Duration = Duration::from_secs(2);
/// Reports closer together than this are read once.
const SETTLE: Duration = Duration::from_millis(40);

enum Command {
    /// Windows said something changed, and when.
    Wake(Word, Instant),
    /// The title of Spotify's window changed ([`WINDOW`]).
    Window,
    Toggle,
    Next,
    Previous,
    /// To this place in the song, in ms, and whether the player took it.
    Seek(u64, SyncSender<bool>),
    Read(SyncSender<Option<NowPlayingView>>),
    /// Which player is current and whether it plays, for a call's pause.
    Heard(SyncSender<Heard>),
    /// A pause or a play for one player, by its app's id, and what came
    /// of it.
    Press(String, Press, SyncSender<Pressed>),
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static THREAD: OnceLock<Sender<Command>> = OnceLock::new();
/// What Spotify's window is called, while it names a song. Never logged.
static WINDOW: Mutex<Option<String>> = Mutex::new(None);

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

/// The open windows' titles, as the dock's apps have them: Spotify's names
/// the song while it plays. Doesn't start the thread.
pub fn windows_changed<'a>(windows: impl Iterator<Item = (&'a Identity, &'a str)>) {
    let title = windows
        .filter(|(identity, title)| names_a_song(title) && is_spotifys(identity))
        .map(|(_, title)| title.to_owned())
        .next();
    let Ok(mut said) = WINDOW.lock() else {
        return;
    };
    if *said == title {
        return;
    }
    *said = title;
    drop(said);
    if let Some(thread) = THREAD.get() {
        let _ = thread.send(Command::Window);
    }
}

/// Moves the song that is shown to `ms`. False where the player doesn't
/// take it. Waits for its answer: not for the main thread.
pub fn seek(ms: u64) -> bool {
    let (reply, answer) = mpsc::sync_channel(1);
    send(Command::Seek(ms, reply)) && answer.recv_timeout(FIRST_READ).unwrap_or(false)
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
    /// The song on: when to read it again, and when what we hold is stale.
    follow: Follow,
    covers: Covers,
    /// What Spotify's window says, beside Windows.
    window: Window,
    /// The cover Windows gave, as a `data:` URL.
    art: Option<String>,
    /// How many songs Windows gave since the start, for the log: no name.
    given: u32,
    /// The song shown and, where it is the window's word, its title.
    shown: Option<(Track, Option<String>)>,
    /// Goes up with each other song shown.
    song: u32,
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
        let _ = wake.send(Command::Wake(word, Instant::now()));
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
    reader.window_says();
    reader.refresh(media.as_ref(), true, "at the start");
    loop {
        // One thing due at a time, so that a press or a word that came
        // meanwhile isn't kept waiting.
        let doubts = reader.window_doubts();
        if media.is_some()
            && let Some(due) = reader
                .follow
                .todo(Instant::now())
                .or_else(|| doubts.then_some(Do::Read))
        {
            if let Do::Anew(why) = due {
                anew(&mut media, &mut reader, why);
            }
            let what = match due {
                Do::Read if doubts => "after the window's title differed",
                Do::Read if reader.follow.following() => "again",
                Do::Read => "at the song's own end",
                Do::Anew(_) => "from the players asked anew",
            };
            reader.refresh(media.as_ref(), true, what);
        }
        // Without the media session, a clock for the next timed try; with
        // it, one for the next reading that follows a word, a press or a
        // song's end. Otherwise nothing but Windows' own word.
        let mut players_due = None;
        let wait = if let Some(media) = &media {
            let now = Instant::now();
            players_due = media.again(now);
            [reader.follow.due(now), reader.window.due(), players_due]
                .into_iter()
                .flatten()
                .min()
                .map(|at| at.saturating_duration_since(now))
        } else {
            ask_again_after(asked).map(|after| after.saturating_sub(last.elapsed()))
        };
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
        let wanted = !matches!(command, None | Some(Command::Wake(..) | Command::Window));
        if media.is_none() && asks_again(asked, last.elapsed(), wanted) {
            media = start();
            asked += 1;
            last = Instant::now();
            info!(
                available = media.is_some(),
                asked, "now playing: asked Windows for its media session again"
            );
            if media.is_some() {
                reader.refresh(media.as_ref(), true, "at the start");
            }
        }
        if players_due.is_some_and(|at| at <= Instant::now())
            && let Some(media) = &media
            && look_at_the_players(media)
        {
            reader.refresh(Some(media), true, "from another player");
        }
        let Some(command) = command else {
            continue;
        };
        match command {
            Command::Wake(word, at) => {
                for command in reader.woken(commands, media.as_ref(), word, at) {
                    reader.handle(command, media.as_ref());
                }
            }
            other => reader.handle(other, media.as_ref()),
        }
    }
}

/// What a reading is called in the log when only the position's word asked
/// for it.
const POSITION: &str = "after a word about the position";

/// The words of one burst, by kind.
#[derive(Debug, Default)]
struct Words {
    song: u32,
    playback: u32,
    position: u32,
    current: u32,
    players: u32,
}

impl Words {
    const fn add(&mut self, word: Word) {
        let count = match word {
            Word::Song => &mut self.song,
            Word::Playback => &mut self.playback,
            Word::Position => &mut self.position,
            Word::Current => &mut self.current,
            Word::Players => &mut self.players,
        };
        *count += 1;
    }

    const fn only_the_position(&self) -> bool {
        self.song + self.playback + self.current + self.players == 0
    }
}

/// Which player is shown now. Says whether that is another one.
fn look_at_the_players(media: &Media) -> bool {
    let another = media.follow();
    if another {
        info!(
            players = media.players(),
            "now playing: another player is shown"
        );
    }
    another
}

/// Windows is asked for its players anew, and the watches are set again.
/// Where it gives none, the ones we have stay.
fn anew(media: &mut Option<Media>, reader: &mut Reader, why: Why) {
    let Some(held) = media else {
        return;
    };
    let before = held.players();
    let fresh = held.anew();
    reader.follow.asked_anew(Instant::now());
    match fresh {
        Ok(fresh) => {
            info!(
                why = why.as_str(),
                before,
                players = fresh.players(),
                "now playing: asked Windows for its players anew"
            );
            *media = Some(fresh);
        }
        Err(err) => warn!(
            %err,
            why = why.as_str(),
            "now playing: asked Windows for its players anew and got none; the old ones stay"
        ),
    }
}

/// Now, as a player's reports count it: ms since 1970.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

/// Milliseconds, for the log.
fn ms(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

impl Reader {
    fn handle(&mut self, command: Command, media: Option<&Media>) {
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
            (Command::Next, Some(media)) => self.skip(media, false),
            (Command::Previous, Some(media)) => self.skip(media, true),
            (Command::Window, media) => self.window_changed(media),
            (Command::Seek(ms, reply), media) => {
                // The jump that follows is ours, no sign of anything.
                self.follow.sought(Instant::now());
                let _ = reply.send(media.is_some_and(|media| media.seek(ms)));
            }
            _ => {}
        }
    }

    /// Windows said something at `at`: reads again. Returns the commands
    /// that came meanwhile.
    fn woken(
        &mut self,
        commands: &Receiver<Command>,
        media: Option<&Media>,
        word: Word,
        at: Instant,
    ) -> Vec<Command> {
        // Apps report in bursts (title, cover, timeline): read once.
        std::thread::sleep(SETTLE);
        let mut words = Words::default();
        words.add(word);
        self.follow.word(word, at);
        let mut later = Vec::new();
        loop {
            match commands.try_recv() {
                Ok(Command::Wake(word, at)) => {
                    words.add(word);
                    self.follow.word(word, at);
                }
                Ok(other) => later.push(other),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        if let Some(media) = media
            && !words.only_the_position()
        {
            look_at_the_players(media);
        }
        if words.only_the_position() {
            // Some players say it every second: no cover for it, and no
            // line unless something came of it.
            self.refresh(media, self.follow.following(), POSITION);
        } else {
            info!(
                song = words.song,
                playback = words.playback,
                position = words.position,
                current = words.current,
                players = words.players,
                "now playing: Windows' word"
            );
            self.refresh(media, true, "after a word");
        }
        later
    }

    /// Our own Next, or Previous (`back`).
    fn skip(&mut self, media: &Media, back: bool) {
        // Counted from the press: the song may change while the player's
        // answer is waited for. And shown as taken at once.
        self.follow.pressed(back, Instant::now());
        self.show_changing();
        let taken = media.skip(back);
        if !taken {
            self.follow.refused();
            self.show_changing();
        }
        info!(
            back,
            taken, "now playing: Next or Previous pressed in Kaleo"
        );
    }

    /// What Spotify's window is called now.
    fn window_says(&mut self) -> bool {
        let title = WINDOW.lock().ok().and_then(|title| title.clone());
        self.window.says(title.as_deref(), Instant::now())
    }

    /// The window's title changed: read again, and where Windows still has
    /// another song, a few times more, as after Windows' own word.
    fn window_changed(&mut self, media: Option<&Media>) {
        if !self.window_says() {
            // It names none any more: nothing to compare.
            self.refresh(media, true, "after the window's title went");
            return;
        }
        self.refresh(media, true, "after the window's title");
        if self.window.differs() {
            self.follow.window(Instant::now());
        }
    }

    /// Whether the window and Windows have differed for long enough: then
    /// Windows is asked for its players anew.
    fn window_doubts(&mut self) -> bool {
        let doubts = self.window.doubts(Instant::now());
        if doubts {
            info!("now playing: the window's title names another song than Windows");
            self.follow.doubt();
        }
        doubts
    }

    /// Reads again and tells the widgets when anything changed. `what` says
    /// in the log what asked for it.
    fn refresh(&mut self, media: Option<&Media>, cover: bool, what: &str) {
        let read = media.and_then(|media| media.read(cover));
        let now = Instant::now();
        let after = self.follow.since(now).map(ms);
        let cover = match &read {
            Some((playing, picture)) => {
                let more = self.follow.more(&playing.track, now);
                self.cover(&playing.track, picture.as_ref(), more)
            }
            None => Cover::None,
        };
        let playing = read.map(|(playing, _)| playing);
        let came = self.follow.read(playing.as_ref(), now, now_ms());
        if came.another {
            self.given = self.given.wrapping_add(1);
        }
        if came.another || came.hold || what != POSITION {
            info!(
                after_ms = after,
                song = self.given,
                came = match (&playing, came.another, came.hold) {
                    (_, _, true) => "none, looking once more",
                    (None, ..) => "none",
                    (_, true, _) => "another song",
                    _ => "the same song",
                },
                playing = playing.as_ref().is_some_and(|playing| playing.playing),
                cover = match cover {
                    Cover::None => "none",
                    Cover::Logo => "the player's logo",
                    Cover::There => "there",
                },
                more = self.follow.following(),
                "now playing: read {what}"
            );
        }
        if let Some(press) = came.press {
            info!(after_ms = ms(press), "now playing: the press was answered");
        }
        if came.hold {
            return;
        }
        let heard = playing
            .as_ref()
            .map_or_else(Heard::default, |playing| Heard {
                source: playing.track.source.clone(),
                playing: playing.playing,
            });
        let shows = self
            .window
            .judge(playing.as_ref().map(|playing| &playing.track), now);
        if !self.window.differs() {
            self.follow.agree();
        }
        let mut art = self.art.clone();
        let playing = match (playing, shows) {
            // The song Windows gives is one the window has left: what is
            // shown stays for the moment.
            (Some(_), Shows::Hold) if self.view.is_some() => return,
            (Some(playing), Shows::Window(track)) => {
                art = None;
                // Where the old song is says nothing about this one.
                Some(Playing {
                    track,
                    position_ms: 0,
                    duration_ms: 0,
                    sampled_ms: 0,
                    ..playing
                })
            }
            (playing, _) => playing,
        };
        let view = playing.map(|playing| {
            self.count(&playing.track, now);
            let icon = self.icon(&playing.track.source);
            let changing = self.follow.changing();
            view_of(&playing, art, icon, self.song, changing)
        });
        if view.is_none() {
            self.shown = None;
        }
        self.publish(view, heard);
    }

    /// Another song is shown: its number, and the end of a press that
    /// waited for it.
    fn count(&mut self, track: &Track, now: Instant) {
        let title = self.window.title().map(ToOwned::to_owned);
        let same = self.shown.as_ref().is_some_and(|(shown, was)| {
            shown == track
                || title
                    .as_deref()
                    .is_some_and(|title| same_song(title, shown))
                || was.as_deref().is_some_and(|was| same_song(was, track))
        });
        if !same {
            self.song = self.song.wrapping_add(1);
            if title.is_some() {
                info!("now playing: the song is shown by the window's title");
                if let Some(press) = self.follow.answered(now) {
                    info!(after_ms = ms(press), "now playing: the press was answered");
                }
            }
        }
        self.shown = Some((track.clone(), title));
    }

    /// Tells at once that a press was taken, or that it wasn't.
    fn show_changing(&mut self) {
        let Some(mut view) = self.view.clone() else {
            return;
        };
        view.changing = self.follow.changing();
        self.publish(Some(view), self.heard.clone());
    }

    fn publish(&mut self, view: Option<NowPlayingView>, heard: Heard) {
        if view == self.view && heard == self.heard {
            return;
        }
        debug!(
            playing = view.as_ref().map(|view| view.playing),
            "now playing: changed"
        );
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
        self.view = view;
    }

    /// The cover a reading brought: shown unless it is the player's logo.
    fn cover(&mut self, track: &Track, picture: Option<&Picture>, more: bool) -> Cover {
        let (cover, put) = self.covers.take(
            track,
            picture.map(|(bytes, _)| mark(bytes)),
            || picture.is_some_and(|(bytes, _)| small(bytes).is_some_and(|it| grey_logo(&it))),
            more,
        );
        match (cover, picture) {
            (Cover::There, Some((bytes, kind))) if put => self.art = Some(data_url(kind, bytes)),
            (Cover::There, _) => {}
            (Cover::None | Cover::Logo, _) => self.art = None,
        }
        cover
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
fn view_of(
    playing: &Playing,
    art: Option<String>,
    icon: Option<String>,
    song: u32,
    changing: bool,
) -> NowPlayingView {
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
        song,
        changing,
    }
}
