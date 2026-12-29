//! Sleep timer: pauses what plays after a set time, or at the end of the
//! track. The core counts, so it works while the page sleeps; every widget
//! and tile shows this one timer, and it is gone when Kaleo Dock quits.
//!
//! With the fade on, the PC's volume goes down over the last minute and
//! back up once the music is paused. A volume outlives the app, so the one
//! to go back to is also in a small file while a fade runs: quitting puts
//! it back ([`settle`]), and after a crash the next start does ([`recover`]).
//! That file is written in one step and goes only once its volume is back.
//! A volume the user changes during the fade is theirs, and stays.

use std::time::Duration;

/// The fade: the last minute.
const FADE: i64 = 60_000;
/// Between two steps of the fade.
const STEP: i64 = 1_000;
/// The longest wait between two looks at the clock, or at the track.
const LOOK_AGAIN: i64 = 60_000;
const LOOK_AT_TRACK: i64 = 3_000;
/// The next track would start before a pause this close to the end.
const BEFORE_NEXT: i64 = 1_000;
/// A player can be slow to say what it plays, and Now playing then has no
/// song for half a minute. Only after this long is there no track any more.
const NO_WORD: i64 = 60_000;
/// A timer that ended while the PC slept is over: whatever plays now was
/// started since.
const TOO_LATE: i64 = 300_000;
/// The longest timer, in minutes.
const LONGEST: u32 = 12 * 60;

/// The timer as the widgets show it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    /// When it began and when the music pauses, in milliseconds since 1970;
    /// none while it is off.
    pub on: Option<(i64, i64)>,
    /// The minutes asked for; none for the end of the track.
    pub minutes: Option<u32>,
    pub fade: bool,
    /// The app that didn't take the last pause.
    pub kept_on: Option<String>,
}

/// What plays, as far as the timer minds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Track {
    name: String,
    playing: bool,
    /// None when the app doesn't say how long it is.
    left: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum End {
    At(i64),
    /// With the end as the last look had it.
    Track {
        name: String,
        at: i64,
        /// Since when nothing says what plays.
        silent: Option<i64>,
    },
}

#[derive(Debug, Clone)]
struct Plan {
    from: i64,
    end: End,
    minutes: Option<u32>,
    fade: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Turn {
    /// The volume's share now, 1 before the fade.
    Go(f32),
    Pause,
    /// Over without a pause.
    Drop,
}

impl Plan {
    fn new(minutes: Option<u32>, fade: bool, track: Option<&Track>, now: i64) -> Option<Self> {
        let end = if let Some(minutes) = minutes {
            End::At(now + i64::from(minutes.clamp(1, LONGEST)) * 60_000)
        } else {
            let track = track?;
            End::Track {
                name: track.name.clone(),
                at: now + track.left?,
                silent: None,
            }
        };
        Some(Self {
            from: now,
            end,
            minutes,
            fade,
        })
    }

    fn at(&self) -> i64 {
        match &self.end {
            End::At(at) | End::Track { at, .. } => *at,
        }
    }

    fn turn(&mut self, track: Option<&Track>, now: i64) -> Turn {
        let mut before = 0;
        if let End::Track { name, at, silent } = &mut self.end {
            before = BEFORE_NEXT;
            let Some(track) = track else {
                let since = *silent.get_or_insert(now);
                // Nothing to pause as long as nothing says that it plays.
                return if now - since < NO_WORD {
                    self.share(before + STEP, now)
                } else {
                    Turn::Drop
                };
            };
            let Some(left) = track.left else {
                return Turn::Drop;
            };
            *silent = None;
            if track.name != *name {
                // The next one began by itself, or the user skipped to it:
                // then its end counts.
                if *at - now <= LOOK_AT_TRACK {
                    return Turn::Pause;
                }
                name.clone_from(&track.name);
            }
            // A paused track's end moves along.
            *at = now + left;
        }
        let left = self.at() - now;
        if left < -TOO_LATE {
            Turn::Drop
        } else if left <= before {
            Turn::Pause
        } else {
            self.share(before, now)
        }
    }

    /// Goes on, with the volume its fade has now, as if `least` were left.
    fn share(&self, least: i64, now: i64) -> Turn {
        let left = (self.at() - now).max(least);
        if self.fade && left < FADE {
            // Below a minute, so the cast is exact.
            #[allow(clippy::cast_precision_loss)]
            let share = left as f32 / FADE as f32;
            Turn::Go(share)
        } else {
            Turn::Go(1.0)
        }
    }

    fn wait(&self, now: i64) -> Duration {
        let left = self.at() - now;
        let (left, most) = match self.end {
            End::At(_) => (left, LOOK_AGAIN),
            End::Track {
                silent: Some(_), ..
            } => return Duration::from_millis(LOOK_AT_TRACK.unsigned_abs()),
            End::Track { .. } => (left - BEFORE_NEXT, LOOK_AT_TRACK),
        };
        let next = if self.fade && left > FADE {
            left - FADE
        } else if self.fade {
            left.min(STEP)
        } else {
            left
        };
        Duration::from_millis(u64::try_from(next.clamp(50, most)).unwrap_or(50))
    }
}

/// A fade under way: the device, its volume before, and the last step.
#[derive(Debug, Clone, PartialEq)]
struct Fade {
    device: String,
    full: f32,
    last: f32,
}

/// Windows may round a volume to the device's own steps.
const NEAR: f32 = 0.015;

impl Fade {
    /// Whether the volume is still the one the fade set.
    fn ours(&self, level: f32) -> bool {
        (level - self.last).abs() <= NEAR
    }

    fn line(&self) -> String {
        format!("{}\n{}\n{}", self.full, self.last, self.device)
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.splitn(3, '\n');
        let mut level = || {
            let level: f32 = lines.next()?.parse().ok()?;
            (0.0..=1.0).contains(&level).then_some(level)
        };
        let (full, last) = (level()?, level()?);
        Some(Self {
            device: lines.next()?.to_owned(),
            full,
            last,
        })
    }
}

/// What became of a volume that was to be put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Back {
    /// It is as it was before the fade, or the user has changed it since.
    Done,
    /// Its device isn't here, or doesn't answer.
    NotYet,
}

/// The volumes to go back to: a file for the fade under way, and one for
/// each earlier fade that couldn't be put back yet. A file goes only once
/// its volume is back.
#[cfg_attr(not(windows), allow(dead_code))]
mod left {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use kaleo_core::found::{self, Found};
    use kaleo_core::patient::patiently;
    use tracing::{info, warn};

    use super::{Back, Fade};

    const FILE: &str = "sleep-volume.txt";
    const EARLIER: &str = "sleep-volume.left-";

    fn earlier(name: &str) -> bool {
        name.starts_with(EARLIER)
            && Path::new(name)
                .extension()
                .is_some_and(|ending| ending == "txt")
    }

    /// Every volume that is still to be put back, the newest first: a later
    /// fade of the same device began where the earlier one had left it.
    pub fn files(dir: &Path) -> Vec<PathBuf> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name == FILE || earlier(name))
            .collect();
        // The one without a time is the newest.
        names.sort_by_key(|name| (name == FILE, name.clone()));
        names.into_iter().rev().map(|name| dir.join(name)).collect()
    }

    /// Puts back what earlier fades left, with `put_back`. It can take
    /// seconds while another program holds a file.
    pub fn put_back(dir: &Path, put_back: impl Fn(&Fade) -> Back) {
        for path in files(dir) {
            let read = |bytes: &[u8]| Fade::parse(std::str::from_utf8(bytes).ok()?);
            match found::look_at_start(&path, read) {
                Found::Whole(fade) if put_back(&fade) == Back::Done => {
                    info!("sleep: the volume of an earlier fade is dealt with");
                    forget(&path);
                }
                // At the next timer or the next start.
                Found::Whole(_) => info!("sleep: a volume's device isn't here yet"),
                Found::Held(err) => warn!(%err, "sleep: a volume's file is held, left for later"),
                // An older version could be cut off as it wrote this.
                Found::Damaged => match found::set_aside(&path) {
                    Ok(_) => warn!("sleep: a volume's file is damaged, kept as a copy"),
                    Err(err) => warn!(%err, "sleep: a volume's file is damaged and held"),
                },
                Found::Missing => forget(&path),
            }
        }
    }

    /// Before a new fade: what is still in the file stays, under another
    /// name. An error if it can't: then there is no fade.
    pub fn make_room(dir: &Path) -> io::Result<()> {
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let aside = dir.join(format!("{EARLIER}{:015}.txt", since.as_millis()));
        match patiently(|| std::fs::rename(dir.join(FILE), &aside)) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    }

    /// The fade under way, whole or not at all.
    pub fn keep(dir: &Path, fade: &Fade) -> io::Result<()> {
        patiently(|| taskbar_guard::atomic::write(&dir.join(FILE), fade.line().as_bytes()))
    }

    /// The fade under way is over and its volume is back.
    pub fn done(dir: &Path) {
        forget(&dir.join(FILE));
    }

    fn forget(path: &Path) {
        if let Err(err) = patiently(|| std::fs::remove_file(path))
            && err.kind() != io::ErrorKind::NotFound
        {
            warn!(%err, "sleep: the volume's file stayed");
        }
    }
}

#[cfg(windows)]
pub use win::{fade, read, recover, settle, start, stop};

#[cfg(windows)]
mod win {
    use std::path::PathBuf;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use tracing::{info, warn};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::core::HSTRING;

    use super::{Back, Fade, Plan, State, Track, Turn, left};
    use crate::local::com::Com;
    use crate::local::ring::now;
    use crate::local::sound;

    /// Another app may be current once the first is paused.
    const TRIES: u8 = 4;
    /// How long an app gets to pause.
    const SETTLE: Duration = Duration::from_millis(700);
    /// The longest a quit waits for the volume: a sound device that hangs
    /// must not hold up the exit, and so the taskbar.
    const QUIT: Duration = Duration::from_millis(200);

    enum Ask {
        Start(Option<u32>, bool),
        Stop,
        Fade(bool),
        Quit(SyncSender<()>),
    }

    static STATE: Mutex<Option<State>> = Mutex::new(None);
    static ASK: Mutex<Option<Sender<Ask>>> = Mutex::new(None);

    pub fn read() -> State {
        STATE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_default()
    }

    /// Starts the timer in place of the one that runs: `minutes` from now,
    /// or at the end of the track.
    pub fn start(minutes: Option<u32>, fade: bool) {
        send(Ask::Start(minutes, fade));
    }

    pub fn stop() {
        ask(Ask::Stop);
    }

    pub fn fade(on: bool) {
        ask(Ask::Fade(on));
    }

    /// Puts the volume back at a quit, if a fade runs. What isn't back in
    /// time stays in the file for the next start.
    pub fn settle() {
        // A timer that is starting right now has no fade yet.
        let Ok(thread) = ASK.try_lock().map(|ask| ask.clone()) else {
            return;
        };
        let (reply, done) = mpsc::sync_channel(1);
        if thread.is_some_and(|thread| thread.send(Ask::Quit(reply)).is_ok())
            && done.recv_timeout(QUIT) == Err(RecvTimeoutError::Timeout)
        {
            warn!("sleep: the volume isn't back in time, the next start puts it back");
        }
    }

    /// Puts back the volume a crash left turned down.
    pub fn recover() {
        if left::files(&dir()).is_empty() {
            return;
        }
        let started = std::thread::Builder::new()
            .name("sleep recover".into())
            .spawn(|| {
                let _com = Com::enter();
                put_back_left();
            });
        if let Err(err) = started {
            warn!(%err, "sleep: no thread to put the volume back");
        }
    }

    /// A fade that starts right after the app waits for the volume of the
    /// last one.
    static LEFT: Mutex<()> = Mutex::new(());

    fn put_back_left() {
        let _one = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
        left::put_back(&dir(), |fade| {
            open(&fade.device).map_or(Back::NotYet, |volume| put_back(&volume, fade))
        });
    }

    /// Tells the thread, if there is one.
    fn ask(what: Ask) -> bool {
        ASK.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|thread| thread.send(what).is_ok())
    }

    /// Tells the thread, which starts with the first timer.
    fn send(what: Ask) {
        let mut thread = ASK.lock().unwrap_or_else(PoisonError::into_inner);
        if thread.is_none() {
            let (sender, asked) = mpsc::channel();
            let started = std::thread::Builder::new()
                .name("sleep timer".into())
                .spawn(move || run(&asked));
            if let Err(err) = started {
                warn!(%err, "sleep: no thread, the timer can't run");
                return;
            }
            *thread = Some(sender);
        }
        if let Some(thread) = thread.as_ref() {
            let _ = thread.send(what);
        }
    }

    fn show(plan: Option<&Plan>, kept_on: Option<String>) {
        let state = plan.map_or_else(
            || State {
                kept_on,
                ..State::default()
            },
            |plan| State {
                on: Some((plan.from, plan.at())),
                minutes: plan.minutes,
                fade: plan.fade,
                kept_on: None,
            },
        );
        *STATE.lock().unwrap_or_else(PoisonError::into_inner) = Some(state);
    }

    fn track() -> Option<Track> {
        let view = crate::now_playing::read()?;
        // Times well inside the whole numbers an f64 holds.
        #[allow(clippy::cast_possible_truncation)]
        let whole = |ms: f64| ms as i64;
        let (length, sampled) = (whole(view.duration_ms), whole(view.sampled_ms));
        let moved = if view.playing && sampled > 0 {
            (now() - sampled).max(0)
        } else {
            0
        };
        Some(Track {
            name: format!("{}\n{}", view.title, view.artist),
            playing: view.playing,
            left: (length > 0).then(|| (length - whole(view.position_ms) - moved).max(0)),
        })
    }

    fn run(asked: &Receiver<Ask>) {
        let _com = Com::enter();
        let mut plan: Option<Plan> = None;
        let mut fader = Fader::default();
        let mut early = None;
        loop {
            let ask = match (early.take(), &plan) {
                (Some(ask), _) => Ok(ask),
                (None, None) => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
                (None, Some(plan)) => asked.recv_timeout(plan.wait(now())),
            };
            match ask {
                Ok(Ask::Start(minutes, fade)) => {
                    fader.end();
                    // One the start couldn't put back.
                    put_back_left();
                    plan = Plan::new(minutes, fade, track().as_ref(), now());
                    info!(minutes, fade, on = plan.is_some(), "sleep: timer set");
                }
                Ok(Ask::Stop) => plan = None,
                Ok(Ask::Fade(on)) => {
                    if let Some(plan) = &mut plan {
                        plan.fade = on;
                    }
                }
                Ok(Ask::Quit(reply)) => {
                    fader.end();
                    let _ = reply.send(());
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let mut kept_on = None;
            if let Some(now_on) = &mut plan {
                let playing = if now_on.minutes.is_none() {
                    track()
                } else {
                    None
                };
                match now_on.turn(playing.as_ref(), now()) {
                    Turn::Go(share) if share < 1.0 => fader.to(share),
                    Turn::Go(_) => fader.end(),
                    Turn::Pause => {
                        match pause(asked) {
                            Ok(app) => kept_on = app,
                            Err(ask) => early = Some(ask),
                        }
                        info!(paused = kept_on.is_none(), "sleep: timer over");
                        plan = None;
                    }
                    Turn::Drop => plan = None,
                }
            }
            if plan.is_none() {
                fader.end();
            }
            show(plan.as_ref(), kept_on);
        }
    }

    /// Pauses every app that plays, one after another. The name of one that
    /// didn't take it, or what was asked meanwhile, which goes first.
    fn pause(asked: &Receiver<Ask>) -> Result<Option<String>, Ask> {
        for _ in 0..TRIES {
            if !track().is_some_and(|track| track.playing) {
                return Ok(None);
            }
            crate::now_playing::toggle();
            if let Ok(ask) = asked.recv_timeout(SETTLE) {
                return Err(ask);
            }
        }
        Ok(crate::now_playing::read()
            .filter(|view| view.playing)
            .map(|view| view.app))
    }

    fn dir() -> PathBuf {
        taskbar_guard::paths::data_dir()
    }

    fn open(device: &str) -> windows::core::Result<IAudioEndpointVolume> {
        // SAFETY: plain creation on a thread with COM.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        // SAFETY: a string that outlives the call.
        let device = unsafe { enumerator.GetDevice(&HSTRING::from(device)) }?;
        // SAFETY: plain activation of a documented interface.
        unsafe { device.Activate(CLSCTX_ALL, None) }
    }

    fn main_device() -> Option<String> {
        // SAFETY: plain creation on a thread with COM.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
        // SAFETY: a plain call; fails without a device.
        let device: IMMDevice =
            unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
        sound::id(&device)
    }

    fn level(volume: &IAudioEndpointVolume) -> Option<f32> {
        // SAFETY: a plain getter on a live endpoint.
        unsafe { volume.GetMasterVolumeLevelScalar() }.ok()
    }

    fn set(volume: &IAudioEndpointVolume, level: f32) -> bool {
        // SAFETY: a plain setter; no context.
        unsafe { volume.SetMasterVolumeLevelScalar(level, std::ptr::null()) }
            .inspect_err(|err| warn!(%err, "sleep: volume not set"))
            .is_ok()
    }

    /// Unless the user has changed it since.
    fn put_back(volume: &IAudioEndpointVolume, fade: &Fade) -> Back {
        match level(volume) {
            Some(level) if !fade.ours(level) => Back::Done,
            Some(_) if set(volume, fade.full) => Back::Done,
            _ => Back::NotYet,
        }
    }

    #[derive(Default)]
    struct Fader {
        on: Option<(IAudioEndpointVolume, Fade)>,
        /// The user took the volume over.
        given_up: bool,
    }

    impl Fader {
        fn to(&mut self, share: f32) {
            if self.given_up {
                return;
            }
            if self.on.is_none() {
                self.on = begin();
            }
            let Some((volume, fade)) = &mut self.on else {
                self.given_up = true;
                return;
            };
            if !level(volume).is_some_and(|level| fade.ours(level)) {
                info!("sleep: the volume was changed by hand, the fade ends");
                self.on = None;
                self.given_up = true;
                left::done(&dir());
                return;
            }
            // The file first, with the step to come: a crash between the
            // two leaves a volume it knows.
            let next = Fade {
                last: fade.full * share,
                ..fade.clone()
            };
            if let Err(err) = left::keep(&dir(), &next) {
                warn!(%err, "sleep: no file for the volume, so no fade");
                if put_back(volume, fade) == Back::Done {
                    left::done(&dir());
                }
                self.on = None;
                self.given_up = true;
                return;
            }
            set(volume, next.last);
            fade.last = level(volume).unwrap_or(next.last);
        }

        /// The volume as it was before the fade.
        fn end(&mut self) {
            if let Some((volume, fade)) = self.on.take()
                && put_back(&volume, &fade) == Back::Done
            {
                left::done(&dir());
            }
            self.given_up = false;
        }
    }

    fn begin() -> Option<(IAudioEndpointVolume, Fade)> {
        let _one = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
        let device = main_device()?;
        let volume = open(&device)
            .inspect_err(|err| warn!(%err, "sleep: no volume to fade"))
            .ok()?;
        let full = level(&volume)?;
        left::make_room(&dir())
            .inspect_err(|err| warn!(%err, "sleep: an earlier volume's file is held, so no fade"))
            .ok()?;
        Some((
            volume,
            Fade {
                device,
                full,
                last: full,
            },
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test may fail here")]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    fn track(name: &str, left: i64) -> Track {
        Track {
            name: name.into(),
            playing: true,
            left: Some(left),
        }
    }

    #[test]
    fn fades_over_the_last_minute_and_then_pauses() {
        let mut plan = Plan::new(Some(30), true, None, 0).unwrap();
        assert_eq!(plan.turn(None, 0), Turn::Go(1.0));
        assert_eq!(plan.wait(0), Duration::from_mins(1));
        assert_eq!(plan.wait(28 * MINUTE + 30_000), Duration::from_secs(30));
        assert_eq!(plan.turn(None, 29 * MINUTE), Turn::Go(1.0));
        assert_eq!(plan.turn(None, 29 * MINUTE + 30_000), Turn::Go(0.5));
        assert_eq!(plan.wait(29 * MINUTE + 30_000), Duration::from_secs(1));
        assert_eq!(plan.turn(None, 30 * MINUTE), Turn::Pause);
    }

    #[test]
    fn without_the_fade_it_sleeps_until_the_end() {
        let mut plan = Plan::new(Some(1), false, None, 0).unwrap();
        assert_eq!(plan.turn(None, 40_000), Turn::Go(1.0));
        assert_eq!(plan.wait(40_000), Duration::from_secs(20));
        assert_eq!(plan.turn(None, 60_000), Turn::Pause);
    }

    #[test]
    fn a_timer_that_ended_while_the_pc_slept_pauses_nothing() {
        let mut plan = Plan::new(Some(30), true, None, 0).unwrap();
        assert_eq!(plan.turn(None, 34 * MINUTE), Turn::Pause);
        assert_eq!(plan.turn(None, 9 * 60 * MINUTE), Turn::Drop);
    }

    #[test]
    fn the_end_of_the_track_comes_just_before_the_next_one() {
        let mut plan = Plan::new(None, false, Some(&track("a", 200_000)), 0).unwrap();
        assert_eq!(plan.wait(0), Duration::from_secs(3));
        assert_eq!(plan.turn(Some(&track("a", 197_000)), 3_000), Turn::Go(1.0));
        assert_eq!(plan.turn(Some(&track("a", 2_000)), 198_000), Turn::Go(1.0));
        assert_eq!(plan.wait(198_000), Duration::from_secs(1));
        assert_eq!(plan.turn(Some(&track("a", 900)), 199_100), Turn::Pause);
    }

    #[test]
    fn a_track_that_ended_early_is_over_and_a_skipped_one_is_not() {
        let began = Plan::new(None, false, Some(&track("a", 200_000)), 0).unwrap();
        let mut ended = began.clone();
        assert_eq!(ended.turn(Some(&track("b", 180_000)), 198_500), Turn::Pause);
        let mut skipped = began;
        assert_eq!(
            skipped.turn(Some(&track("b", 180_000)), 50_000),
            Turn::Go(1.0)
        );
        assert_eq!(skipped.at(), 230_000);
    }

    #[test]
    fn a_paused_tracks_end_moves_along() {
        let mut plan = Plan::new(None, false, Some(&track("a", 100_000)), 0).unwrap();
        let paused = Track {
            playing: false,
            ..track("a", 60_000)
        };
        assert_eq!(plan.turn(Some(&paused), 500_000), Turn::Go(1.0));
        assert_eq!(plan.at(), 560_000);
        // Closed: a minute later there is nothing left to pause.
        assert_eq!(plan.turn(None, 501_000), Turn::Go(1.0));
        assert_eq!(plan.turn(None, 560_999), Turn::Go(1.0));
        assert_eq!(plan.turn(None, 561_000), Turn::Drop);
    }

    #[test]
    fn a_player_that_says_nothing_for_a_while_keeps_its_timer() {
        let mut plan = Plan::new(None, true, Some(&track("a", 100_000)), 0).unwrap();
        assert_eq!(plan.turn(None, 10_000), Turn::Go(1.0));
        assert_eq!(plan.wait(10_000), Duration::from_secs(3));
        // It answers again: its own time counts, and so does the next silence.
        assert_eq!(plan.turn(Some(&track("a", 60_000)), 40_000), Turn::Go(1.0));
        assert_eq!(plan.at(), 100_000);
        assert!(matches!(plan.turn(None, 80_000), Turn::Go(share) if share < 1.0));
        // Past the end without a word: no pause into the dark, and no hurry.
        assert!(matches!(plan.turn(None, 101_000), Turn::Go(share) if share < 0.1));
        assert_eq!(plan.wait(101_000), Duration::from_secs(3));
        // The next track has begun meanwhile.
        assert_eq!(plan.turn(Some(&track("b", 180_000)), 110_000), Turn::Pause);
    }

    #[test]
    fn a_track_of_unknown_length_has_no_end_to_wait_for() {
        let radio = Track {
            left: None,
            ..track("radio", 0)
        };
        assert!(Plan::new(None, true, Some(&radio), 0).is_none());
        assert!(Plan::new(None, true, None, 0).is_none());
        assert_eq!(Plan::new(Some(0), true, None, 0).unwrap().at(), MINUTE);
    }

    #[test]
    fn the_volume_to_go_back_to_is_read_as_it_was_written() {
        let fade = Fade {
            device: "{0.0.0.00000000}.{an id}".into(),
            full: 0.64,
            last: 0.32,
        };
        assert_eq!(Fade::parse(&fade.line()), Some(fade.clone()));
        assert!(fade.ours(0.33));
        assert!(!fade.ours(0.4));
        assert_eq!(Fade::parse("2\n0\nx"), None);
        assert_eq!(Fade::parse("0.5"), None);
        assert_eq!(Fade::parse(""), None);
    }

    fn fade(device: &str, full: f32, last: f32) -> Fade {
        Fade {
            device: device.into(),
            full,
            last,
        }
    }

    /// What `left::put_back` is asked to put back, with the devices that are
    /// here.
    fn asked(dir: &std::path::Path, here: &[&str]) -> Vec<Fade> {
        let seen = std::cell::RefCell::new(Vec::new());
        left::put_back(dir, |fade| {
            seen.borrow_mut().push(fade.clone());
            if here.contains(&fade.device.as_str()) {
                Back::Done
            } else {
                Back::NotYet
            }
        });
        seen.into_inner()
    }

    /// KD-097: a held file counted as nothing to do, and was deleted: the
    /// volume stayed at 6%.
    #[test]
    fn a_held_volume_is_put_back_later_and_never_deleted_before() {
        let dir = tempfile::tempdir().unwrap();
        let crashed = fade("speakers", 0.64, 0.06);
        left::keep(dir.path(), &crashed).unwrap();
        let file = dir.path().join("sleep-volume.txt");
        let hold = crate::local::kept::testing::Hold::new(&file);
        assert_eq!(asked(dir.path(), &["speakers"]), []);
        assert_eq!(left::files(dir.path()).len(), 1, "it stays");
        drop(hold);
        // The next timer, or the next start.
        assert_eq!(asked(dir.path(), &["speakers"]), [crashed]);
        assert_eq!(left::files(dir.path()).len(), 0);
    }

    #[test]
    fn a_volume_that_was_cut_off_is_kept_as_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sleep-volume.txt");
        std::fs::write(&file, "0.64\n0.0").unwrap();
        assert_eq!(asked(dir.path(), &["speakers"]), []);
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert!(matches!(names.as_slice(), [one] if one.contains(".corrupt-")));
        // Asked about once, not at every start.
        assert_eq!(left::files(dir.path()).len(), 0);
    }

    #[test]
    fn a_new_fade_never_costs_an_earlier_ones_volume() {
        let dir = tempfile::tempdir().unwrap();
        let headset = fade("headset", 0.5, 0.05);
        left::keep(dir.path(), &headset).unwrap();
        assert_eq!(
            asked(dir.path(), &["speakers"]),
            std::slice::from_ref(&headset)
        );
        // The headset isn't here: a fade on the speakers comes and goes.
        left::make_room(dir.path()).unwrap();
        left::keep(dir.path(), &fade("speakers", 0.8, 0.4)).unwrap();
        left::done(dir.path());
        assert_eq!(asked(dir.path(), &["headset"]), [headset]);
        assert_eq!(left::files(dir.path()).len(), 0);
        // Nothing there is no trouble.
        left::make_room(dir.path()).unwrap();
    }

    #[test]
    fn the_newest_goes_back_first() {
        let dir = tempfile::tempdir().unwrap();
        let first = fade("headset", 0.64, 0.06);
        let second = fade("headset", 0.06, 0.01);
        left::keep(dir.path(), &first).unwrap();
        left::make_room(dir.path()).unwrap();
        left::keep(dir.path(), &second).unwrap();
        // So 1% becomes 6%, and that becomes the user's 64% again.
        assert_eq!(asked(dir.path(), &["headset"]), [second, first]);
    }

    /// A crash in the middle of a write leaves the last step whole: the file
    /// is replaced, not written over.
    #[test]
    fn a_step_is_written_whole() {
        use std::io::Read;

        let dir = tempfile::tempdir().unwrap();
        let before = fade("speakers", 0.64, 0.32);
        left::keep(dir.path(), &before).unwrap();
        let mut open = std::fs::File::open(dir.path().join("sleep-volume.txt")).unwrap();
        left::keep(dir.path(), &fade("speakers", 0.64, 0.3)).unwrap();
        let mut text = String::new();
        open.read_to_string(&mut text).unwrap();
        assert_eq!(Fade::parse(&text), Some(before));
    }
}
