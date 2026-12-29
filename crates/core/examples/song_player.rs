//! A player of our own for CI (`scripts/ci/songs.ps1`): it publishes songs
//! to Windows' media session as Spotify does, from a window of its own, and
//! plays no sound. It does what it is told on its standard input, one
//! command a line, so a script can publish a song late, without its word,
//! with the wrong cover first, or from a session that has just been
//! replaced. Never shipped.
//!
//! `song_player <log file>`. Commands:
//!
//! ```text
//! open            the window and its session, playing
//! close           both gone
//! anew            a new window and session, and only then the old ones gone
//! song N          song N, with its own cover
//! logo N          song N, with the player's logo as the cover
//! cover           the cover of the song that is on
//! at MS LENGTH    where the song is and how long it is, in ms
//! play | pause
//! changing N      it says it changes, as while it skips; still song N
//! title N         the window's title says song N ("Artist - Title")
//! title -         the window's title is the player's name
//! next MS         from now on, Next publishes the next song MS later
//! next never      Next is taken and nothing changes
//! in MS COMMAND   any of these, MS later
//! windows         what Windows itself says of each player, asked anew
//! quit
//! ```
//!
//! Each thing done is a line in the log file: the time in ms since 1970,
//! then the words of the command, and for Next `pressed N` as it comes.
//! The songs are made up: "Kaleo song 7" by "Kaleo artist 7".

#[cfg(not(windows))]
fn main() {
    println!("song_player runs on Windows only");
}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    player::run()
}

#[cfg(windows)]
mod player {
    use std::fs::File;
    use std::io::{BufRead, Write};
    use std::sync::mpsc::{self, Sender, TryRecvError};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls as Controls,
        SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs as Pressed,
        SystemMediaTransportControlsTimelineProperties as Timeline,
    };
    use windows::Storage::Streams::{
        DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference,
    };
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE,
        PeekMessageW, RegisterClassW, SW_SHOWMINNOACTIVE, SetWindowTextW, ShowWindow,
        WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{Error, HSTRING, Result, factory, w};

    /// The player's name, as its window says it while no song is on.
    const NAME: &str = "Kaleo player";
    /// The side of its pictures.
    const SIDE: u32 = 96;

    enum Told {
        Line(String),
        Next,
        End,
    }

    struct Session {
        hwnd: HWND,
        controls: Controls,
        token: i64,
    }

    struct Player {
        log: File,
        told: Sender<Told>,
        session: Option<Session>,
        song: u32,
        /// After how long Next changes the song; never without it.
        next: Option<Duration>,
        /// The next song, and when.
        coming: Option<Instant>,
        /// What `in` put off.
        later: Vec<(Instant, String)>,
    }

    pub fn run() -> Result<()> {
        // SAFETY: plain call, once, on this thread's start.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        let path = std::env::args().nth(1).unwrap_or_default();
        let log = File::create(&path)
            .map_err(|err| Error::new(windows::Win32::Foundation::E_FAIL, err.to_string()))?;
        let (told, tells) = mpsc::channel();
        let lines = told.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                if lines.send(Told::Line(line)).is_err() {
                    return;
                }
            }
            // The script is gone: so is the player.
            let _ = lines.send(Told::End);
        });
        register()?;
        let mut player = Player {
            log,
            told,
            session: None,
            song: 0,
            next: Some(Duration::ZERO),
            coming: None,
            later: Vec::new(),
        };
        player.say("ready");
        loop {
            pump();
            match tells.try_recv() {
                Ok(Told::Line(line)) => {
                    let words: Vec<&str> = line.split_whitespace().collect();
                    if words == ["quit"] {
                        break;
                    }
                    if let Err(err) = player.does(&words) {
                        player.say(&format!("failed {line}: {err}"));
                    }
                }
                Ok(Told::Next) => {
                    let (song, after) = (player.song, player.next);
                    player.say(&format!("pressed {song}"));
                    player.coming = after.map(|after| Instant::now() + after);
                }
                Ok(Told::End) | Err(TryRecvError::Disconnected) => break,
                Err(TryRecvError::Empty) => {}
            }
            let now = Instant::now();
            while let Some(at) = player.later.iter().position(|(at, _)| *at <= now) {
                let (_, line) = player.later.remove(at);
                let words: Vec<&str> = line.split_whitespace().collect();
                if let Err(err) = player.does(&words) {
                    player.say(&format!("failed {line}: {err}"));
                }
            }
            if player.coming.is_some_and(|at| at <= Instant::now()) {
                player.coming = None;
                let next = player.song + 1;
                if let Err(err) = player.publish(next, false) {
                    player.say(&format!("failed next: {err}"));
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        player.close();
        player.say("quit");
        Ok(())
    }

    impl Player {
        fn say(&mut self, what: &str) {
            let at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_millis());
            let _ = writeln!(self.log, "{at} {what}");
            let _ = self.log.flush();
        }

        fn does(&mut self, words: &[&str]) -> Result<()> {
            let number = |at: usize| words.get(at).and_then(|word| word.parse::<u32>().ok());
            match (words.first().copied().unwrap_or_default(), number(1)) {
                ("open", _) => self.open()?,
                ("close", _) => self.close(),
                ("anew", _) => {
                    let new = self.made()?;
                    self.close();
                    self.session = Some(new);
                }
                ("song", Some(song)) => return self.publish(song, false),
                ("logo", Some(song)) => return self.publish(song, true),
                ("cover", _) => {
                    let song = self.song;
                    self.cover(&picture(song))?;
                }
                ("at", Some(at)) => self.at(at, number(2).unwrap_or(0))?,
                ("play", _) => self.playing(MediaPlaybackStatus::Playing)?,
                ("changing", _) => self.playing(MediaPlaybackStatus::Changing)?,
                ("pause", _) => self.playing(MediaPlaybackStatus::Paused)?,
                ("title", song) => self.title(song)?,
                ("next", after) => {
                    self.next = after.map(|ms| Duration::from_millis(ms.into()));
                }
                ("in", Some(ms)) => {
                    let at = Instant::now() + Duration::from_millis(ms.into());
                    self.later.push((at, words[2..].join(" ")));
                    return Ok(());
                }
                ("windows", _) => {
                    let says = says()?;
                    self.say(&format!("windows says {says}"));
                    return Ok(());
                }
                _ => {
                    self.say(&format!("unknown {}", words.join(" ")));
                    return Ok(());
                }
            }
            self.say(&words.join(" "));
            Ok(())
        }

        /// The song goes to Windows; the line is written once it is there.
        fn publish(&mut self, song: u32, logo: bool) -> Result<()> {
            let session = self.session.as_ref().ok_or_else(Error::empty)?;
            let display = session.controls.DisplayUpdater()?;
            display.SetType(MediaPlaybackType::Music)?;
            let music = display.MusicProperties()?;
            music.SetTitle(&HSTRING::from(format!("Kaleo song {song}")))?;
            music.SetArtist(&HSTRING::from(format!("Kaleo artist {song}")))?;
            let cover = if logo { logo_picture() } else { picture(song) };
            display.SetThumbnail(&stream(&cover)?)?;
            display.Update()?;
            self.song = song;
            self.say(&format!("{} {song}", if logo { "logo" } else { "song" }));
            Ok(())
        }

        fn cover(&self, picture: &[u8]) -> Result<()> {
            let session = self.session.as_ref().ok_or_else(Error::empty)?;
            let display = session.controls.DisplayUpdater()?;
            display.SetThumbnail(&stream(picture)?)?;
            display.Update()
        }

        fn at(&self, at: u32, length: u32) -> Result<()> {
            let session = self.session.as_ref().ok_or_else(Error::empty)?;
            let ticks = |ms: u32| TimeSpan {
                Duration: i64::from(ms) * 10_000,
            };
            let timeline = Timeline::new()?;
            timeline.SetStartTime(ticks(0))?;
            timeline.SetMinSeekTime(ticks(0))?;
            timeline.SetEndTime(ticks(length))?;
            timeline.SetMaxSeekTime(ticks(length))?;
            timeline.SetPosition(ticks(at))?;
            session.controls.UpdateTimelineProperties(&timeline)
        }

        fn playing(&self, status: MediaPlaybackStatus) -> Result<()> {
            let session = self.session.as_ref().ok_or_else(Error::empty)?;
            session.controls.SetPlaybackStatus(status)
        }

        fn title(&self, song: Option<u32>) -> Result<()> {
            let session = self.session.as_ref().ok_or_else(Error::empty)?;
            let title = song.map_or_else(
                || NAME.to_owned(),
                |song| format!("Kaleo artist {song} - Kaleo song {song}"),
            );
            // SAFETY: a live window of this thread and a string that outlives the call.
            unsafe { SetWindowTextW(session.hwnd, &HSTRING::from(title)) }
        }

        fn open(&mut self) -> Result<()> {
            self.close();
            self.session = Some(self.made()?);
            Ok(())
        }

        fn made(&self) -> Result<Session> {
            // SAFETY: plain call; the module lives as long as the process.
            let module = unsafe { GetModuleHandleW(None) }?;
            // SAFETY: the class is registered; no pointers beyond static strings.
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("KaleoSongPlayer"),
                    &HSTRING::from(NAME),
                    WS_OVERLAPPEDWINDOW,
                    40,
                    40,
                    320,
                    120,
                    None,
                    None,
                    Some(module.into()),
                    None,
                )
            }?;
            // On the taskbar and off the screen: it covers no widget.
            // SAFETY: a live window of this thread.
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWMINNOACTIVE) };
            let interop = factory::<Controls, ISystemMediaTransportControlsInterop>()?;
            // SAFETY: a live window of this thread.
            let controls: Controls = unsafe { interop.GetForWindow(hwnd) }?;
            controls.SetIsEnabled(true)?;
            controls.SetIsPlayEnabled(true)?;
            controls.SetIsPauseEnabled(true)?;
            controls.SetIsNextEnabled(true)?;
            controls.SetIsPreviousEnabled(true)?;
            let told = self.told.clone();
            let token = controls.ButtonPressed(&TypedEventHandler::<Controls, Pressed>::new(
                move |_, pressed| {
                    if pressed.as_ref().and_then(|it| it.Button().ok()) == Some(Button::Next) {
                        let _ = told.send(Told::Next);
                    }
                    Ok(())
                },
            ))?;
            controls.SetPlaybackStatus(MediaPlaybackStatus::Playing)?;
            Ok(Session {
                hwnd,
                controls,
                token,
            })
        }

        fn close(&mut self) {
            let Some(session) = self.session.take() else {
                return;
            };
            let _ = session.controls.RemoveButtonPressed(session.token);
            let _ = session
                .controls
                .SetPlaybackStatus(MediaPlaybackStatus::Closed);
            let _ = session.controls.SetIsEnabled(false);
            // SAFETY: a live window of this thread.
            let _ = unsafe { DestroyWindow(session.hwnd) };
        }
    }

    /// What Windows says of each player, asked with a manager of its own:
    /// whether a song was there to be shown at all.
    fn says() -> Result<String> {
        let manager = Manager::RequestAsync()?.join()?;
        let current = manager
            .GetCurrentSession()
            .and_then(|session| session.SourceAppUserModelId())
            .unwrap_or_default();
        let mut players = Vec::new();
        for session in manager.GetSessions()? {
            let title = session.TryGetMediaPropertiesAsync()?.join()?.Title()?;
            let plays = session.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
            let source = session.SourceAppUserModelId()?;
            players.push(format!(
                "[{title}] of {source} {}{}",
                if plays { "plays" } else { "stands" },
                if source == current { ", current" } else { "" }
            ));
        }
        Ok(players.join("; "))
    }

    unsafe extern "system" fn proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // SAFETY: the arguments Windows gave.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn register() -> Result<()> {
        // SAFETY: plain call; the module lives as long as the process.
        let module = unsafe { GetModuleHandleW(None) }?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module.into(),
            lpszClassName: w!("KaleoSongPlayer"),
            ..WNDCLASSW::default()
        };
        // SAFETY: a class of static strings and a static procedure.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            return Err(Error::from_thread());
        }
        Ok(())
    }

    fn pump() {
        let mut msg = MSG::default();
        // SAFETY: an out-parameter that outlives the call.
        while unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: the message Windows just gave.
            unsafe { DispatchMessageW(&raw const msg) };
        }
    }

    fn stream(bytes: &[u8]) -> Result<RandomAccessStreamReference> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(bytes)?;
        writer.StoreAsync()?.join()?;
        writer.FlushAsync()?.join()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        RandomAccessStreamReference::CreateFromStream(&stream)
    }

    /// A song's cover: magenta for an odd one, green for an even one, both
    /// far from anything the dock draws, with the song's number in one
    /// pixel so that no two are the same file.
    fn picture(song: u32) -> Vec<u8> {
        let ground = if song % 2 == 1 {
            [230, 0, 200]
        } else {
            [0, 210, 60]
        };
        let mark = u8::try_from(song % 200).unwrap_or(0);
        png(|x, y| {
            if (x, y) == (0, 0) {
                [mark, 0, 0]
            } else {
                ground
            }
        })
    }

    /// The player's logo as Spotify gives its own: white on even grey.
    fn logo_picture() -> Vec<u8> {
        png(|x, y| {
            let (dx, dy) = (x.abs_diff(SIDE / 2), y.abs_diff(SIDE / 2));
            if dx * dx + dy * dy < 28 * 28 {
                [255; 3]
            } else {
                [83; 3]
            }
        })
    }

    fn png(pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, SIDE, SIDE);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let pixels: Vec<u8> = (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| (x, y)))
            .flat_map(|(x, y)| pixel(x, y))
            .collect();
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&pixels);
        }
        out
    }
}
