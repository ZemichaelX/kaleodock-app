//! Sound, on a thread of its own ([`Aside`]): Windows' sound service may be
//! late at sign-in, may be restarted, and may keep a call for good
//! (KD-219). Everything to do with it is made, asked and dropped here (COM,
//! MTA); the tray's thread only hears what came of it.

use std::time::{Duration, Instant};

use kaleo_core::aside::{Answer, Aside, Work};
use kaleo_core::control::{OutputDevice, OutputSwitch, SettingsPage};
use kaleo_core::notes;
use kaleo_core::tray::{Sound, Wake};
use kaleo_core::win::audio::{Audio, Microphone};
use kaleo_core::win::service::{ServiceWatch, worth_waiting_for};
use tracing::{debug, info};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::ipc::PxRect;

/// A tooltip asked for longer ago is let go: the pointer has left.
const NOTE_WITHIN: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub(super) enum Ask {
    /// Sets it all up, anew if it was: at the start, and when Windows'
    /// service has started or stopped.
    Open,
    /// The default device changed, or one came or went.
    Devices,
    /// The volume or mute changed.
    Volume,
    /// The microphone's mute changed.
    Mic,
    SetVolume(u8),
    SetMuted(bool),
    SetOutput(String),
    SetMicMuted(bool),
    /// The Control Center opened or closed: the devices and the microphone
    /// are only read for it.
    Watch(bool),
    /// The sound tile's tooltip, asked for then.
    Note(PxRect, Instant),
}

/// What there is now.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Now {
    /// The default playback device. `None` without one, or without the
    /// service.
    pub sound: Option<Sound>,
    /// Read for the Control Center, which was open then.
    pub watched: bool,
    pub outputs: Vec<OutputDevice>,
    pub mic_muted: Option<bool>,
}

/// What Windows calls when something changed. Each only posts to the
/// tray's thread, which asks here.
#[derive(Clone)]
pub(super) struct Wakes {
    pub devices: Wake,
    pub volume: Wake,
    pub mic: Wake,
    pub service: Wake,
}

pub(super) fn aside(
    wakes: Wakes,
    tell: impl Fn(Answer, Now) + Send + Sync + 'static,
) -> Aside<Ask> {
    Aside::new("sound", move |work| run(&work, &wakes, &tell))
}

fn run(work: &Work<Ask>, wakes: &Wakes, tell: &impl Fn(Answer, Now)) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life. The audio objects live and die on this thread.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let service = ServiceWatch::new("Audiosrv", wakes.service.clone())
        .inspect_err(|err| info!(%err, "sound: its service isn't watched"));
    let mut part = Part {
        wakes,
        audio: None,
        mic: None,
        now: Now::default(),
    };
    while let Some((asks, turn)) = work.next() {
        for ask in asks {
            part.take(ask);
        }
        part.now.sound = part.audio.as_ref().and_then(Audio::sound);
        let settled = part.audio.is_some() || worth_waiting_for(&service);
        tell(turn.answer(settled), part.now.clone());
    }
}

struct Part<'a> {
    wakes: &'a Wakes,
    audio: Option<Audio>,
    mic: Option<Microphone>,
    now: Now,
}

impl Part<'_> {
    fn take(&mut self, ask: Ask) {
        match ask {
            Ask::Open => {
                // The old one first: it was the service's before.
                self.audio = None;
                self.audio = Audio::new(self.wakes.devices.clone(), self.wakes.volume.clone())
                    .inspect_err(|err| info!(%err, "tray: no sound service yet, so no sound tile"))
                    .ok();
                self.look_wider();
            }
            Ask::Devices => {
                if let Some(audio) = &mut self.audio {
                    audio.refresh();
                }
                self.look_wider();
            }
            Ask::Volume => {}
            Ask::Mic => self.read_mic(),
            Ask::SetVolume(percent) => {
                if let Some(audio) = &self.audio {
                    audio.set_volume(percent);
                }
            }
            Ask::SetMuted(muted) => {
                if let Some(audio) = &self.audio {
                    audio.set_muted(muted);
                }
            }
            Ask::SetOutput(id) => {
                switch_output(self.audio.as_ref(), &id);
                self.read_outputs();
            }
            Ask::SetMicMuted(muted) => {
                if let Some(mic) = &self.mic {
                    mic.set_muted(muted);
                }
            }
            Ask::Watch(on) => {
                self.now.watched = on;
                self.look_wider();
            }
            Ask::Note(anchor, asked) => {
                if asked.elapsed() < NOTE_WITHIN {
                    self.show_note(anchor);
                }
            }
        }
    }

    /// The devices and the microphone, for the Control Center. The default
    /// microphone may be another one now. Closed, what was read last stays
    /// for its next open.
    fn look_wider(&mut self) {
        self.mic = None;
        if self.now.watched {
            self.mic = Microphone::open(self.wakes.mic.clone());
            self.read_outputs();
            self.read_mic();
        }
    }

    fn read_outputs(&mut self) {
        self.now.outputs = self.audio.as_ref().map(Audio::outputs).unwrap_or_default();
    }

    fn read_mic(&mut self) {
        self.now.mic_muted = self.mic.as_ref().and_then(Microphone::muted);
    }

    fn show_note(&self, anchor: PxRect) {
        let lines = self.audio.as_ref().and_then(|audio| {
            let sound = audio.sound()?;
            let (device, interface) = audio.names().unwrap_or_default();
            Some(notes::sound(sound, &device, &interface))
        });
        if let Some((title, detail)) = lines {
            crate::flyout::show_note("sound", title, detail, anchor);
        } else {
            debug!("sound: nothing for its tooltip");
        }
    }
}

/// Makes a playback device the default; Windows' sound settings when that
/// doesn't take.
fn switch_output(audio: Option<&Audio>, id: &str) {
    let switched = audio.map_or(OutputSwitch::OpenSettings, |audio| audio.set_output(id));
    info!(?switched, "control: playback device chosen");
    if switched == OutputSwitch::OpenSettings {
        super::open_page(SettingsPage::Sound);
    }
}
