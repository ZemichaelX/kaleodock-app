//! Waveform: how loud the PC's sound is, twelve times a second, with its
//! bass, mid and treble and its beat.
//!
//! Windows lends a program the sound on its way to the speakers. Each
//! piece is measured and dropped at once: no sound is kept, written or
//! sent. It only runs while a page asks, which it does every two seconds
//! as long as a Waveform can be seen and something plays.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "small counts and shares of 1"
)]

use std::collections::VecDeque;

/// Steps a second.
const STEPS: u32 = 12;
/// Pieces a second the beat is found in.
const PIECES: u32 = 100;
/// The pieces kept for the beat: ten seconds, and the fewest it needs.
const HEARD: usize = 10 * PIECES as usize;
const ENOUGH: usize = 6 * PIECES as usize;
/// Steps between two looks for the beat, and between two parts told.
const LOOK: u32 = 2 * STEPS;
const TELL: u32 = STEPS;
/// The bands' edges, in hertz.
const BASS: f32 = 250.0;
const TREBLE: f32 = 4_000.0;
/// Below this it is silent.
const SILENT: f32 = 1e-4;

/// The bands' shares, 0 to 100, over the last seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub bass: u8,
    pub mid: u8,
    pub treble: u8,
    /// Beats a minute, once it is steady.
    pub beat: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// 0 to 100 of the loudest of the last seconds, so a quiet volume
    /// doesn't make it flat.
    pub level: u8,
    /// Once a second.
    pub parts: Option<Parts>,
}

/// Lets through what is below its edge.
#[derive(Debug, Clone, Copy)]
struct Below {
    share: f32,
    once: f32,
    twice: f32,
}

impl Below {
    fn new(edge: f32, rate: f32) -> Self {
        Self {
            share: 1.0 - (-std::f32::consts::TAU * edge / rate).exp(),
            once: 0.0,
            twice: 0.0,
        }
    }

    fn pass(&mut self, sample: f32) -> f32 {
        self.once += self.share * (sample - self.once);
        self.twice += self.share * (self.once - self.twice);
        self.twice
    }
}

/// Energy in the bands.
#[derive(Debug, Clone, Copy, Default)]
struct Energy {
    all: f32,
    bass: f32,
    mid: f32,
    treble: f32,
}

#[derive(Debug)]
struct Meter {
    bass: Below,
    rest: Below,
    /// Samples in a piece.
    piece: u32,
    /// The piece so far, and the last one's loudness.
    now: Energy,
    count: u32,
    before: f32,
    /// How much louder each piece was than the one before.
    onsets: VecDeque<f32>,
    /// The step so far.
    step: Energy,
    samples: u32,
    steps: u32,
    loudest: f32,
    /// Each band over the last seconds.
    slow: Energy,
    beat: Option<f32>,
    /// The same twice in a row.
    steady: bool,
}

impl Meter {
    fn new(rate: u32) -> Self {
        let hertz = rate as f32;
        Self {
            bass: Below::new(BASS, hertz),
            rest: Below::new(TREBLE, hertz),
            piece: (rate / PIECES).max(1),
            now: Energy::default(),
            count: 0,
            before: 0.0,
            onsets: VecDeque::with_capacity(HEARD + 1),
            step: Energy::default(),
            samples: 0,
            steps: 0,
            loudest: 0.0,
            slow: Energy::default(),
            beat: None,
            steady: false,
        }
    }

    fn hear(&mut self, sample: f32) {
        let bass = self.bass.pass(sample);
        let below = self.rest.pass(sample);
        let (mid, treble) = (below - bass, sample - below);
        self.now.all += sample * sample;
        self.now.bass += bass * bass;
        self.now.mid += mid * mid;
        self.now.treble += treble * treble;
        self.count += 1;
        if self.count == self.piece {
            self.close();
        }
    }

    fn close(&mut self) {
        let piece = std::mem::take(&mut self.now);
        // Drums and bass lines carry the beat. A logarithm, as ears have.
        let loud = (1.0 + 1e4 * (piece.bass + 0.5 * piece.mid) / self.piece as f32).ln();
        self.onsets.push_back((loud - self.before).max(0.0));
        self.before = loud;
        if self.onsets.len() > HEARD {
            self.onsets.pop_front();
        }
        self.step.all += piece.all;
        self.step.bass += piece.bass;
        self.step.mid += piece.mid;
        self.step.treble += piece.treble;
        self.samples += self.count;
        self.count = 0;
    }

    /// What was heard since the last step.
    fn step(&mut self) -> Step {
        let heard = std::mem::take(&mut self.step);
        let count = std::mem::take(&mut self.samples).max(1) as f32;
        let loud = (heard.all / count).sqrt();
        self.loudest = loud.max(self.loudest * 0.985);
        let level = if self.loudest < SILENT {
            0.0
        } else {
            (loud / self.loudest).powf(1.2)
        };
        // About two seconds back.
        let ease = |slow: &mut f32, now: f32| *slow += 0.05 * (now / count - *slow);
        ease(&mut self.slow.all, heard.all);
        ease(&mut self.slow.bass, heard.bass);
        ease(&mut self.slow.mid, heard.mid);
        ease(&mut self.slow.treble, heard.treble);
        self.steps += 1;
        if self.steps.is_multiple_of(LOOK) {
            self.look();
        }
        Step {
            level: percent(level),
            parts: self.steps.is_multiple_of(TELL).then(|| self.parts()),
        }
    }

    fn parts(&self) -> Parts {
        // 0 is 40 dB below the loudest.
        let share = |energy: f32| {
            let loud = energy.sqrt();
            if self.loudest < SILENT || loud < SILENT / 100.0 {
                return 0;
            }
            percent(1.0 + (loud / self.loudest).log10() / 2.0)
        };
        Parts {
            bass: share(self.slow.bass),
            mid: share(self.slow.mid),
            treble: share(self.slow.treble),
            beat: self
                .beat
                .filter(|_| self.steady)
                .map(|beat| beat.round() as u16),
        }
    }

    fn look(&mut self) {
        let found = beat(self.onsets.make_contiguous());
        self.steady = match (self.beat, found) {
            (Some(was), Some(now)) => (was - now).abs() < 0.03 * was,
            _ => false,
        };
        self.beat = found;
    }
}

fn percent(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// The beats a minute in how the loudness jumps, if it repeats clearly.
fn beat(onsets: &[f32]) -> Option<f32> {
    if onsets.len() < ENOUGH {
        return None;
    }
    let mean = onsets.iter().sum::<f32>() / onsets.len() as f32;
    let like = |lag: usize| {
        let pairs = onsets.iter().zip(&onsets[lag..]);
        pairs.map(|(a, b)| (a - mean) * (b - mean)).sum::<f32>() / (onsets.len() - lag) as f32
    };
    let whole = like(0);
    if whole <= f32::EPSILON {
        return None;
    }
    let minute = 60.0 * PIECES as f32;
    // 60 to 180 a minute; of a beat and its double, the one nearer 110.
    let scored = (33..=100_usize).map(|lag| {
        let octaves = (minute / lag as f32 / 110.0).log2();
        (lag, like(lag) / whole * (-0.5 * octaves * octaves).exp())
    });
    let (lag, score) = scored.max_by(|a, b| a.1.total_cmp(&b.1))?;
    if score < 0.2 {
        return None;
    }
    // Between two pieces, where the curve is highest.
    let (left, top, right) = (like(lag - 1), like(lag), like(lag + 1));
    let bend = left - 2.0 * top + right;
    let shift = if bend < 0.0 {
        0.5 * (left - right) / bend
    } else {
        0.0
    };
    Some(minute / (lag as f32 + shift.clamp(-0.5, 0.5)))
}

#[cfg(windows)]
pub use capture::watch;

#[cfg(windows)]
mod capture {
    use std::collections::HashMap;
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use tauri::AppHandle;
    use tauri_specta::Event;
    use tracing::{debug, info, warn};
    use windows::Win32::Media::Audio::{
        AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
        IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
        WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
    use windows::core::{GUID, Result};

    use super::super::com::Com;
    use super::super::{ring, sound};
    use super::{Meter, STEPS, Step};

    /// A page that asks no more gets no more. It asks every two seconds.
    const LEASE: i64 = 5_000;
    /// The sound Windows keeps for us between two steps, in 100 ns.
    const HELD: i64 = 5_000_000;
    /// `KSDATAFORMAT_SUBTYPE_IEEE_FLOAT`, and its tag in the older form.
    const FLOAT: GUID = GUID::from_u128(0x0000_0003_0000_0010_8000_00aa_0038_9b71);
    const TAG_FLOAT: u16 = 3;
    const TAG_LONG: u16 = 0xFFFE;

    #[derive(Debug, Default)]
    struct Pages {
        /// By the window's label, until when.
        until: Option<HashMap<String, i64>>,
        runs: bool,
    }

    static PAGES: Mutex<Pages> = Mutex::new(Pages {
        until: None,
        runs: false,
    });

    /// The window `label` can see a Waveform, for the next few seconds.
    pub fn watch(app: &AppHandle, label: String) {
        let mut pages = PAGES.lock().unwrap_or_else(PoisonError::into_inner);
        pages
            .until
            .get_or_insert_default()
            .insert(label, ring::now() + LEASE);
        if pages.runs {
            return;
        }
        let app = app.clone();
        let started = std::thread::Builder::new()
            .name("waveform".into())
            .spawn(move || run(&app));
        match started {
            Ok(_) => pages.runs = true,
            Err(err) => warn!(%err, "waveform: no thread"),
        }
    }

    /// The windows to tell; none ends the thread.
    fn watching() -> Vec<String> {
        let mut pages = PAGES.lock().unwrap_or_else(PoisonError::into_inner);
        let now = ring::now();
        let until = pages.until.get_or_insert_default();
        until.retain(|_, until| *until > now);
        let labels: Vec<String> = until.keys().cloned().collect();
        pages.runs = !labels.is_empty();
        labels
    }

    fn run(app: &AppHandle) {
        let _com = Com::enter();
        info!("waveform: listening");
        let mut ear: Option<Ear> = None;
        let mut steps = 0_u32;
        loop {
            let labels = watching();
            if labels.is_empty() {
                break;
            }
            // Every two seconds: the sound may go to another device now, or
            // there was none.
            if steps.is_multiple_of(2 * STEPS) {
                let device = main_device();
                if ear.as_ref().map(|ear| &ear.device) != device.as_ref().map(|(id, _)| id) {
                    ear = device.and_then(|(id, device)| {
                        Ear::open(id, &device)
                            .inspect_err(|err| debug!(%err, "waveform: no sound to hear"))
                            .ok()
                            .flatten()
                    });
                }
            }
            steps = steps.wrapping_add(1);
            std::thread::sleep(Duration::from_secs(1) / STEPS);
            let heard = ear.as_mut().map(Ear::step);
            match heard {
                Some(Ok(step)) => tell(app, &labels, step),
                Some(Err(err)) => {
                    debug!(%err, "waveform: the device went away");
                    ear = None;
                }
                None => {}
            }
        }
        info!("waveform: done");
    }

    fn tell(app: &AppHandle, labels: &[String], step: Step) {
        for label in labels {
            if let Err(err) = crate::ipc::WaveChanged(step.into()).emit_to(app, label.as_str()) {
                warn!(%err, label, "waveform: a window was not told");
            }
        }
    }

    fn main_device() -> Option<(String, IMMDevice)> {
        // SAFETY: plain creation on a thread with COM.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
        // SAFETY: a plain call; fails without a device.
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
        Some((sound::id(&device)?, device))
    }

    /// The sound on its way to one device.
    struct Ear {
        device: String,
        client: IAudioClient,
        capture: IAudioCaptureClient,
        channels: usize,
        meter: Meter,
    }

    impl Drop for Ear {
        fn drop(&mut self) {
            // SAFETY: a plain call on a live client.
            let _ = unsafe { self.client.Stop() };
        }
    }

    impl Ear {
        /// None for a format this doesn't read. Windows mixes in 32-bit
        /// floats.
        fn open(device: String, from: &IMMDevice) -> Result<Option<Self>> {
            // SAFETY: plain activation of a documented interface.
            let client: IAudioClient = unsafe { from.Activate(CLSCTX_ALL, None) }?;
            // SAFETY: Windows allocates it; freed below.
            let format = unsafe { client.GetMixFormat() }?;
            let read = floats(format);
            // SAFETY: a live format of the device's own; no session.
            let opened = unsafe {
                client.Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    AUDCLNT_STREAMFLAGS_LOOPBACK,
                    HELD,
                    0,
                    format,
                    None,
                )
            };
            // SAFETY: allocated by `GetMixFormat`, and not used again.
            unsafe { CoTaskMemFree(Some(format.cast())) };
            opened?;
            let Some((channels, rate)) = read else {
                return Ok(None);
            };
            // SAFETY: an initialised client.
            let capture = unsafe { client.GetService() }?;
            // SAFETY: as above.
            unsafe { client.Start() }?;
            Ok(Some(Self {
                device,
                client,
                capture,
                channels,
                meter: Meter::new(rate),
            }))
        }

        /// Measures what has come in.
        fn step(&mut self) -> Result<Step> {
            // SAFETY: a plain call on a live client.
            while unsafe { self.capture.GetNextPacketSize() }? > 0 {
                let mut data = std::ptr::null_mut();
                let (mut frames, mut flags) = (0, 0);
                // SAFETY: out-parameters that outlive the call.
                unsafe {
                    self.capture.GetBuffer(
                        &raw mut data,
                        &raw mut frames,
                        &raw mut flags,
                        None,
                        None,
                    )
                }?;
                let frame = self.channels * size_of::<f32>();
                let length = usize::try_from(frames).unwrap_or(0) * frame;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0.cast_unsigned() != 0;
                if !silent && !data.is_null() {
                    // SAFETY: Windows lends `frames` whole frames until
                    // `ReleaseBuffer`.
                    let sound = unsafe { std::slice::from_raw_parts(data, length) };
                    for frame in sound.chunks_exact(frame) {
                        let (samples, _) = frame.as_chunks::<4>();
                        let sum: f32 = samples.iter().map(|one| f32::from_ne_bytes(*one)).sum();
                        self.meter.hear(sum / self.channels as f32);
                    }
                }
                // SAFETY: gives back exactly what `GetBuffer` lent.
                unsafe { self.capture.ReleaseBuffer(frames) }?;
            }
            Ok(self.meter.step())
        }
    }

    /// The channels and samples a second of a format in 32-bit floats.
    fn floats(format: *const WAVEFORMATEX) -> Option<(usize, u32)> {
        // SAFETY: a live format from `GetMixFormat`; the struct is packed,
        // so it is copied.
        let plain = unsafe { format.read_unaligned() };
        let float = match plain.wFormatTag {
            TAG_FLOAT => true,
            TAG_LONG => {
                // SAFETY: this tag says the longer struct is there.
                let long = unsafe { format.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned() };
                let kind = long.SubFormat;
                kind == FLOAT
            }
            _ => false,
        };
        let (bits, channels, rate) = (plain.wBitsPerSample, plain.nChannels, plain.nSamplesPerSec);
        (float && bits == 32 && channels > 0).then_some((usize::from(channels), rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// `seconds` of a sound, and each step of it.
    fn steps(seconds: u32, sound: impl Fn(f32) -> f32) -> Vec<Step> {
        let mut meter = Meter::new(RATE);
        let mut steps = Vec::new();
        for at in 0..seconds * RATE {
            meter.hear(sound(at as f32 / RATE as f32));
            if (at + 1).is_multiple_of(RATE / STEPS) {
                steps.push(meter.step());
            }
        }
        steps
    }

    fn tone(hertz: f32, at: f32) -> f32 {
        0.5 * (std::f32::consts::TAU * hertz * at).sin()
    }

    fn last(steps: &[Step]) -> Option<Parts> {
        steps.iter().rev().find_map(|step| step.parts)
    }

    /// A drum `beats` times a minute.
    fn drum(beats: f32, at: f32) -> f32 {
        let since = at % (60.0 / beats);
        tone(90.0, at) * (-since * 25.0).exp()
    }

    #[test]
    fn a_steady_tone_is_full_and_silence_empty() {
        assert!(
            steps(2, |at| tone(440.0, at))
                .iter()
                .skip(2)
                .all(|step| step.level > 95)
        );
        assert!(steps(2, |_| 0.0).iter().all(|step| step.level == 0));
        assert_eq!(
            last(&steps(2, |_| 0.0)),
            Some(Parts {
                bass: 0,
                mid: 0,
                treble: 0,
                beat: None
            })
        );
    }

    #[test]
    fn a_quiet_volume_looks_the_same() {
        let shape = |volume: f32| -> Vec<u8> {
            let sound = move |at: f32| volume * drum(120.0, at);
            steps(3, sound).iter().map(|step| step.level).collect()
        };
        let (loud, quiet) = (shape(1.0), shape(0.05));
        assert!(loud.iter().zip(&quiet).all(|(a, b)| a.abs_diff(*b) <= 1));
        assert!(loud.iter().any(|level| *level < 60));
    }

    #[test]
    fn each_band_hears_its_own() {
        let parts = |hertz: f32| last(&steps(4, move |at| tone(hertz, at)));
        let low = parts(60.0).map(|one| one.bass > one.mid && one.mid > one.treble);
        let middle = parts(1_000.0).map(|one| one.mid > one.bass && one.mid > one.treble);
        let high = parts(12_000.0).map(|one| one.treble > one.mid && one.mid > one.bass);
        assert_eq!([low, middle, high], [Some(true); 3]);
    }

    #[test]
    fn it_finds_the_beat() {
        for beats in [72.0, 92.0, 128.0, 140.0] {
            let found = last(&steps(14, move |at| drum(beats, at))).and_then(|parts| parts.beat);
            let near = found.is_some_and(|found| (f32::from(found) - beats).abs() <= 1.0);
            assert!(near, "{beats}: {found:?}");
        }
    }

    #[test]
    fn a_tone_or_noise_has_no_beat() {
        assert_eq!(
            last(&steps(12, |at| tone(200.0, at))).and_then(|parts| parts.beat),
            None
        );
        let noise =
            |at: f32| ((at * 48_000.0).round() * 12.9898).sin().rem_euclid(0.001) * 1_000.0 - 0.5;
        assert_eq!(last(&steps(12, noise)).and_then(|parts| parts.beat), None);
    }
}
