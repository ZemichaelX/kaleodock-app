//! Sleep timer: pauses what plays after a set time, or at the end of the
//! track. The core counts, so it works while the page sleeps; every widget
//! and tile shows this one timer, and it is gone when Kaleo Dock quits.
//!
//! With the fade on, the PC's volume goes down over the last minute and
//! back up once the music is paused. A volume outlives the app, so the one
//! to go back to is also in a small file while a fade runs: quitting puts
//! it back ([`settle`]), and after a crash the next start does ([`recover`]).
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
        if let End::Track { name, at } = &mut self.end {
            before = BEFORE_NEXT;
            let Some((track, left)) = track.and_then(|track| Some((track, track.left?))) else {
                return Turn::Drop;
            };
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
        } else if self.fade && left < FADE {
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

    use super::{Fade, Plan, State, Track, Turn};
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
        if !file().exists() {
            return;
        }
        let started = std::thread::Builder::new()
            .name("sleep recover".into())
            .spawn(|| {
                let _com = Com::enter();
                let left = std::fs::read_to_string(file())
                    .ok()
                    .and_then(|text| Fade::parse(&text));
                if let Some(fade) = left {
                    match open(&fade.device) {
                        Ok(volume) => put_back(&volume, &fade),
                        // Its device isn't here: it is tried again at the
                        // next start.
                        Err(_) => return,
                    }
                }
                forget();
            });
        if let Err(err) = started {
            warn!(%err, "sleep: no thread to put the volume back");
        }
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

    fn file() -> PathBuf {
        taskbar_guard::paths::data_dir().join("sleep-volume.txt")
    }

    fn forget() {
        if let Err(err) = std::fs::remove_file(file())
            && err.kind() != std::io::ErrorKind::NotFound
        {
            warn!(%err, "sleep: the volume's file stayed");
        }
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

    fn set(volume: &IAudioEndpointVolume, level: f32) {
        // SAFETY: a plain setter; no context.
        if let Err(err) = unsafe { volume.SetMasterVolumeLevelScalar(level, std::ptr::null()) } {
            warn!(%err, "sleep: volume not set");
        }
    }

    /// Unless the user has changed it since.
    fn put_back(volume: &IAudioEndpointVolume, fade: &Fade) {
        if level(volume).is_some_and(|level| fade.ours(level)) {
            set(volume, fade.full);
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
                forget();
                return;
            }
            // The file first, with the step to come: a crash between the
            // two leaves a volume it knows.
            let next = Fade {
                last: fade.full * share,
                ..fade.clone()
            };
            if let Err(err) = std::fs::write(file(), next.line()) {
                warn!(%err, "sleep: no file for the volume, so no fade");
                put_back(volume, fade);
                self.on = None;
                self.given_up = true;
                return;
            }
            set(volume, next.last);
            fade.last = level(volume).unwrap_or(next.last);
        }

        /// The volume as it was before the fade.
        fn end(&mut self) {
            if let Some((volume, fade)) = self.on.take() {
                put_back(&volume, &fade);
                forget();
            }
            self.given_up = false;
        }
    }

    fn begin() -> Option<(IAudioEndpointVolume, Fade)> {
        let device = main_device()?;
        let volume = open(&device)
            .inspect_err(|err| warn!(%err, "sleep: no volume to fade"))
            .ok()?;
        let full = level(&volume)?;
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
        // Nothing left to pause.
        assert_eq!(plan.turn(None, 501_000), Turn::Drop);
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
}
