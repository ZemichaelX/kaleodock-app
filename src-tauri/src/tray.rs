//! The tray tiles' service: battery, Wi-Fi, sound and the clock's format.
//!
//! One thread owns the readers (`kaleo_core::win::{power, wifi, audio,
//! clock}`) and sleeps on a channel. Windows' callbacks only post to it:
//! the charge or the power source changed, the Wi-Fi adapter or the
//! network list changed, the volume or the default device changed. The
//! thread re-reads that part and tells the dock only when what a tile
//! shows changed. Nothing polls; with nothing changing it never wakes.
//!
//! Setting the volume or mute goes through the same thread, which owns the
//! audio objects (COM, MTA).

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use kaleo_core::settings::{LoadOutcome, SettingsStore};
use kaleo_core::tray::{Battery, ClockFormat, Output, Signal, Sound, Wake, Wifi};
use kaleo_core::win::audio::Audio;
use kaleo_core::win::power::{self, PowerWatch};
use kaleo_core::win::wifi::WifiWatch;
use kaleo_core::win::{apps::shell, clock};
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::ipc::{BatteryView, ClockView, SoundView, TrayChanged, TrayTile, TrayView, WifiView};

/// What woke the thread.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Message {
    Power,
    Wifi,
    Devices,
    Volume,
    /// Windows broadcast a settings change: the clock's format may differ.
    Settings,
    Seconds(bool),
    SetVolume(u8),
    SetMuted(bool),
}

static SENDER: OnceLock<Mutex<Sender<Message>>> = OnceLock::new();
/// What the tiles show now, for `get_tray`.
static CURRENT: Mutex<Option<TrayView>> = Mutex::new(None);

/// Starts the thread; it reads everything once and tells the dock.
pub fn start(app: &AppHandle, seconds: bool) {
    let (sender, messages) = channel();
    let wakes = sender.clone();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || run(&app, &wakes, &messages, seconds));
    match spawned {
        Ok(_) => {
            let _ = SENDER.set(Mutex::new(sender));
        }
        Err(err) => warn!(%err, "tray: no thread, so no tray tiles"),
    }
}

fn send(message: Message) {
    if let Some(sender) = SENDER.get()
        && let Ok(sender) = sender.lock()
    {
        let _ = sender.send(message);
    }
}

/// Windows changed a setting: the clock's regional format is read again.
pub fn settings_changed() {
    send(Message::Settings);
}

/// "Show seconds on the clock" changed.
pub fn set_seconds(seconds: bool) {
    send(Message::Seconds(seconds));
}

pub fn set_volume(percent: u8) {
    send(Message::SetVolume(percent.min(100)));
}

pub fn set_muted(muted: bool) {
    send(Message::SetMuted(muted));
}

/// What the tiles show now. `None` until the thread has read it once.
pub fn current() -> Option<TrayView> {
    CURRENT.lock().ok().and_then(|current| current.clone())
}

/// A click on a tile: Windows' own panel for it, until the Control Center
/// comes. Blocks while the shell starts it: call it off the IPC callback.
pub fn open(tile: TrayTile) {
    let target = match tile {
        TrayTile::Battery => "ms-settings:batterysaver",
        TrayTile::Wifi => "ms-availablenetworks:",
        TrayTile::Sound => "ms-settings:sound",
        TrayTile::Clock => "ms-actioncenter:",
    };
    info!(?tile, target, "tray: opened Windows' panel");
    if let Err(err) = shell::open(target, None, false) {
        warn!(%err, ?tile, "tray: Windows' panel did not open");
    }
}

/// "Show seconds" from the clock's menu: saved to settings.json, keeping
/// everything else in it, and shown at once. A file from a newer Kaleo
/// Dock is never overwritten.
pub fn save_seconds(seconds: bool) {
    set_seconds(seconds);
    std::thread::spawn(move || write_seconds(seconds));
}

fn write_seconds(seconds: bool) {
    let store = SettingsStore::in_dir(&taskbar_guard::paths::data_dir());
    let (mut settings, outcome) = match store.read() {
        Ok(settings) => (settings, LoadOutcome::Loaded),
        Err(_) => store.load(),
    };
    if let LoadOutcome::NewerVersionKept { version } = outcome {
        warn!(
            version,
            "clock: seconds not saved, the settings file is from a newer Kaleo Dock"
        );
        return;
    }
    settings.dock.clock_seconds = seconds;
    match store.save(&settings) {
        Ok(()) => info!(seconds, "clock: seconds saved"),
        Err(err) => warn!(%err, "clock: seconds not saved"),
    }
}

/// Windows' date and time settings, from the clock's menu.
pub fn open_date_and_time() {
    std::thread::spawn(|| {
        if let Err(err) = shell::open("ms-settings:dateandtime", None, false) {
            warn!(%err, "clock: date and time settings did not open");
        }
    });
}

fn wake(sender: &Sender<Message>, message: Message) -> Wake {
    let sender = Mutex::new(sender.clone());
    Arc::new(move || {
        if let Ok(sender) = sender.lock() {
            let _ = sender.send(message);
        }
    })
}

fn run(app: &AppHandle, wakes: &Sender<Message>, messages: &Receiver<Message>, seconds: bool) {
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life. The audio objects live and die on this thread.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _power = PowerWatch::new(wake(wakes, Message::Power));
    let wifi = WifiWatch::new(wake(wakes, Message::Wifi));
    let mut audio = Audio::new(wake(wakes, Message::Devices), wake(wakes, Message::Volume))
        .inspect_err(|err| warn!(%err, "tray: no sound service, so no sound tile"))
        .ok();
    let mut view = TrayView {
        battery: power::battery().map(battery_view),
        wifi: wifi.as_ref().and_then(WifiWatch::wifi).map(wifi_view),
        sound: audio.as_ref().and_then(Audio::sound).map(sound_view),
        clock: clock_view(clock::format(), seconds),
    };
    #[cfg(feature = "bench")]
    let sample = crate::bench::tray_sample();
    #[cfg(feature = "bench")]
    if let Some(sample) = &sample {
        view.clone_from(sample);
        view.clock.seconds = seconds;
    }
    info!(
        battery = view.battery.is_some(),
        wifi = view.wifi.is_some(),
        sound = view.sound.is_some(),
        hour12 = view.clock.hour12,
        seconds,
        "tray: ready"
    );
    publish(app, &view);

    while let Ok(first) = messages.recv() {
        // A burst (a slider drag, a dozen WLAN notifications): each part is
        // read once.
        let mut batch = vec![first];
        batch.extend(messages.try_iter());
        let mut next = view.clone();
        for message in &batch {
            match *message {
                Message::SetVolume(percent) => {
                    if let Some(audio) = &audio {
                        audio.set_volume(percent);
                    }
                }
                Message::SetMuted(muted) => {
                    if let Some(audio) = &audio {
                        audio.set_muted(muted);
                    }
                }
                Message::Devices => {
                    if let Some(audio) = &mut audio {
                        audio.refresh();
                    }
                }
                Message::Seconds(on) => next.clock.seconds = on,
                Message::Power | Message::Wifi | Message::Volume | Message::Settings => {}
            }
        }
        let has = |wanted: &[Message]| batch.iter().any(|message| wanted.contains(message));
        if has(&[Message::Power]) {
            next.battery = power::battery().map(battery_view);
        }
        if has(&[Message::Wifi]) {
            next.wifi = wifi.as_ref().and_then(WifiWatch::wifi).map(wifi_view);
        }
        if has(&[Message::Volume, Message::Devices])
            || batch
                .iter()
                .any(|message| matches!(message, Message::SetVolume(_) | Message::SetMuted(_)))
        {
            next.sound = audio.as_ref().and_then(Audio::sound).map(sound_view);
        }
        if has(&[Message::Settings]) {
            let format = clock::format();
            next.clock = clock_view(format, next.clock.seconds);
        }
        #[cfg(feature = "bench")]
        if let Some(sample) = &sample {
            let seconds = next.clock.seconds;
            next.clone_from(sample);
            next.clock.seconds = seconds;
        }
        if next == view {
            continue;
        }
        debug!(?next, "tray: changed");
        log_change(&view, &next);
        view = next;
        publish(app, &view);
    }
}

/// States worth a line in the log (never the network's name).
fn log_change(before: &TrayView, after: &TrayView) {
    let charging = |view: &TrayView| view.battery.map(|battery| battery.charging);
    if charging(before) != charging(after) {
        info!(charging = ?charging(after), "tray: power source changed");
    }
    let wifi = |view: &TrayView| {
        view.wifi.as_ref().map(|wifi| match wifi {
            WifiView::Off => "off",
            WifiView::Disconnected => "disconnected",
            WifiView::Connecting => "connecting",
            WifiView::Connected { .. } => "connected",
        })
    };
    if wifi(before) != wifi(after) {
        info!(wifi = ?wifi(after), "tray: Wi-Fi changed");
    }
    let output = |view: &TrayView| view.sound.map(|sound| sound.headphones);
    if output(before) != output(after) {
        info!(headphones = ?output(after), "tray: playback device changed");
    }
    if before.clock != after.clock {
        info!(
            hour12 = after.clock.hour12,
            seconds = after.clock.seconds,
            "tray: clock format changed"
        );
    }
}

fn publish(app: &AppHandle, view: &TrayView) {
    if let Ok(mut current) = CURRENT.lock() {
        *current = Some(view.clone());
    }
    if let Err(err) = TrayChanged(view.clone()).emit(app) {
        warn!(%err, "tray: the dock was not told");
    }
}

fn battery_view(battery: Battery) -> BatteryView {
    BatteryView {
        percent: battery.percent,
        charging: battery.charging,
        plugged: battery.plugged,
    }
}

fn wifi_view(wifi: Wifi) -> WifiView {
    match wifi {
        Wifi::Off => WifiView::Off,
        Wifi::Disconnected => WifiView::Disconnected,
        Wifi::Connecting => WifiView::Connecting,
        Wifi::Connected { name, signal } => WifiView::Connected {
            name,
            strong: signal == Signal::Strong,
        },
    }
}

fn sound_view(sound: Sound) -> SoundView {
    SoundView {
        volume: sound.volume,
        muted: sound.muted,
        headphones: sound.output == Output::Headphones,
    }
}

fn clock_view(format: ClockFormat, seconds: bool) -> ClockView {
    ClockView {
        locale: format.locale,
        hour12: format.hour12,
        seconds,
    }
}
