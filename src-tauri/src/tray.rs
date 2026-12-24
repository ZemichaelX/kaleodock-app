//! The tray tiles' service: battery, Wi-Fi, sound and the clock's format.
//!
//! One thread owns the readers (`kaleo_core::win::{power, clock}`) and
//! sleeps on a channel. Windows' callbacks only post to it:
//! the charge or the power source changed, the Wi-Fi adapter or the
//! network list changed, the volume or the default device changed. The
//! thread re-reads that part and tells the dock only when what a tile
//! shows changed. Nothing polls; with nothing changing it never wakes.
//!
//! Sound ([`sound`]) and the network ([`connection`]) have a thread of
//! their own each: Windows' services for them may be late, restart or keep
//! a call for good, and the battery, the clock and Do Not Disturb go on
//! without them (KD-219). This thread asks them and hears what they say.
//!
//! The Control Center's readers (radios, brightness, battery saver) live on
//! this thread too, but only while the
//! Control Center watches (`watch_control`): closed, none is loaded and
//! none wakes the thread.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use kaleo_core::aside::{Answer, Aside, Due};
use kaleo_core::control::{OutputDevice, RadioKind, RadioState, SettingsPage};
use kaleo_core::notes::{self, BatteryTime};
use kaleo_core::settings::{DockSettings, TrayOrder};
use kaleo_core::tray::{Battery, ClockFormat, Link, Output, Sound, Wake, Wifi};
use kaleo_core::win::brightness::Brightness;
use kaleo_core::win::power::{self, PowerWatch};
use kaleo_core::win::radios::Radios;
use kaleo_core::win::{apps::shell, clock, desktop_layer};
use taskbar_guard::Origin;
use tauri::AppHandle;
use tauri_specta::Event;
use tracing::{debug, info, warn};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

mod connection;
mod sound;

use crate::ipc::{
    BatteryView, ClockView, ControlChanged, ControlView, OutputView, PxRect, QuietView, RadioTile,
    RadioView, SoundView, TrayChanged, TrayTile, TrayView, WeekView, WifiView, WiredLink,
    order_view,
};
use crate::quiet::Quiet;
use crate::warm::Warm;

/// What woke the thread.
#[derive(Debug, Clone, PartialEq)]
enum Message {
    Power,
    Wifi,
    Devices,
    Volume,
    /// What sound's thread says, and the network's.
    Sound(Answer, sound::Now),
    Network(Answer, Wifi),
    /// Windows' service for it started or stopped.
    SoundService,
    WifiService,
    /// Windows broadcast a settings change: the clock's format may differ.
    Settings,
    Seconds(bool),
    /// The tiles' order changed (dragged, or settings.json edited).
    Order(TrayOrder),
    SetVolume(u8),
    SetMuted(bool),
    /// The Control Center opened or closed.
    WatchControl(bool),
    Radios,
    Brightness,
    BatterySaver,
    SetRadio(RadioKind, bool),
    SetBrightness(u8),
    SetOutput(String),
    /// The default microphone's mute changed.
    Mic,
    SetMicMuted(bool),
    /// The pointer rested on a tile: its tooltip's lines are read now.
    Tooltip(TrayTile, PxRect),
    /// The quiet thread has news: Windows' Do Not Disturb changed (in
    /// Windows or by us), or it has checked the route.
    Quiet,
    SetQuiet(bool, Origin),
    SetWarm(bool),
    SetWarmStrength(u8),
}

static SENDER: OnceLock<Mutex<Sender<Message>>> = OnceLock::new();
/// What the tiles show now, for `get_tray`.
static CURRENT: Mutex<Option<TrayView>> = Mutex::new(None);
/// What the Control Center shows now, while it watches, for `get_control`.
static CONTROL: Mutex<Option<ControlView>> = Mutex::new(None);

/// Starts the thread; it reads everything once and tells the dock.
pub fn start(app: &AppHandle, saved: DockSettings) {
    let (sender, messages) = channel();
    let wakes = sender.clone();
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || run(&app, &wakes, &messages, saved));
    match spawned {
        Ok(_) => {
            let _ = SENDER.set(Mutex::new(sender));
        }
        Err(err) => warn!(%err, "tray: no thread, so no tray tiles"),
    }
}

/// Sends `message` to the tray's thread. `false` when there is none to
/// take it.
fn send(message: Message) -> bool {
    if let Some(sender) = SENDER.get()
        && let Ok(sender) = sender.lock()
    {
        return sender.send(message).is_ok();
    }
    false
}

/// Kaleo's own Do Not Disturb asks ([`set_quiet_auto`]): how many were
/// made, and how many the tray's thread has handed on to Windows' thread.
/// An ask waits in the tray's queue in between. What the tray then says of
/// Do Not Disturb is from before an ask that was made but not handed on:
/// whoever asked reads it as on the way, not as the answer (KD-106).
static QUIET_ASKS_MADE: AtomicU64 = AtomicU64::new(0);
static QUIET_ASKS_HANDED: AtomicU64 = AtomicU64::new(0);

/// How many of Kaleo's own Do Not Disturb asks were made so far.
pub fn quiet_asks_made() -> u64 {
    QUIET_ASKS_MADE.load(Ordering::SeqCst)
}

/// How many of them the tray's thread has handed on. Read on that thread
/// as it publishes, it says which asks the published state already
/// includes.
pub fn quiet_asks_handed() -> u64 {
    QUIET_ASKS_HANDED.load(Ordering::SeqCst)
}

/// Windows changed a setting: the clock's regional format is read again.
pub fn settings_changed() {
    send(Message::Settings);
}

/// "Show seconds on the clock" changed.
pub fn set_seconds(seconds: bool) {
    send(Message::Seconds(seconds));
}

/// The tiles' order changed.
pub fn set_order(order: TrayOrder) {
    send(Message::Order(order));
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

pub fn watch_control(on: bool) {
    send(Message::WatchControl(on));
}

/// What the Control Center shows now. `None` while it doesn't watch.
pub fn control() -> Option<ControlView> {
    CONTROL.lock().ok().and_then(|control| control.clone())
}

pub fn set_radio(radio: RadioTile, on: bool) {
    let kind = match radio {
        RadioTile::Wifi => RadioKind::Wifi,
        RadioTile::Bluetooth => RadioKind::Bluetooth,
    };
    send(Message::SetRadio(kind, on));
}

pub fn set_brightness(percent: u8) {
    send(Message::SetBrightness(percent.min(100)));
}

pub fn set_output(id: String) {
    send(Message::SetOutput(id));
}

/// The Do Not Disturb tile: a switch by hand, which every exit leaves as
/// the user set it.
pub fn set_quiet(on: bool) {
    crate::scenes::by_hand(on);
    send(Message::SetQuiet(on, Origin::Manual));
}

/// A change Kaleo makes on its own, which an exit puts back unless the
/// user has switched it by hand since: Do not disturb with an end
/// (`local/quiet_until.rs`), Smart moments (`crate::moments`), a Scene's
/// (`crate::scenes`) and the measurement build's cue (`bench`).
pub fn set_quiet_auto(on: bool) {
    // Counted before it is sent: the tray's thread may take it at once.
    QUIET_ASKS_MADE.fetch_add(1, Ordering::SeqCst);
    if !send(Message::SetQuiet(on, Origin::Auto)) {
        // Nobody took it: it is not on its way.
        QUIET_ASKS_MADE.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn set_warm_screen(on: bool) {
    send(Message::SetWarm(on));
}

/// How warm the tint is, 0 to 100.
pub fn set_warm_strength(percent: u8) {
    send(Message::SetWarmStrength(percent));
}

pub fn set_mic_muted(muted: bool) {
    send(Message::SetMicMuted(muted));
}

/// The battery or sound tile's tooltip, read on its thread and shown by the
/// flyout.
pub fn tooltip(tile: TrayTile, anchor: PxRect) {
    send(Message::Tooltip(tile, anchor));
}

/// Windows' own page for a setting no app may switch, or for one that just
/// refused. Off the calling thread: the shell can take a moment.
pub fn open_page(page: SettingsPage) {
    std::thread::spawn(move || {
        info!(?page, "control: opened Windows' page");
        if let Err(err) = shell::open(page.uri(), None, false) {
            warn!(%err, ?page, "control: Windows' page did not open");
        }
    });
}

/// "Show seconds" from the clock's menu: shown at once and saved to
/// settings.json, keeping everything else in it.
pub fn save_seconds(seconds: bool) {
    set_seconds(seconds);
    crate::settings_write::change("clock: seconds", move |settings| {
        settings.dock.clock_seconds = seconds;
    });
}

/// The tiles dragged into a new order: shown at once and saved.
pub fn save_order(order: TrayOrder) {
    set_order(order);
    crate::settings_write::change("tray: order", move |settings| {
        settings.dock.tray_order = order;
    });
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
            let _ = sender.send(message.clone());
        }
    })
}

/// The Control Center's readers, while it watches.
struct Control {
    radios: Option<Radios>,
    brightness: Option<Brightness>,
    _brightness_watch: Option<PowerWatch>,
    _saver_watch: PowerWatch,
}

impl Control {
    fn start(wakes: &Sender<Message>) -> Self {
        let radios = Radios::new(&wake(wakes, Message::Radios))
            .inspect_err(|err| warn!(%err, "control: no radios service, so no radio tiles"))
            .ok();
        let brightness = Brightness::open();
        let brightness_watch = brightness
            .as_ref()
            .map(|_| PowerWatch::brightness(wake(wakes, Message::Brightness)));
        Self {
            radios,
            brightness,
            _brightness_watch: brightness_watch,
            _saver_watch: PowerWatch::battery_saver(wake(wakes, Message::BatterySaver)),
        }
    }

    fn view(&self, sound: &sound::Now, warm: &Warm) -> ControlView {
        let radio = |kind| {
            self.radios
                .as_ref()
                .and_then(|radios| radios.state(kind))
                .map(radio_view)
        };
        ControlView {
            wifi: radio(RadioKind::Wifi),
            bluetooth: radio(RadioKind::Bluetooth),
            brightness: self.brightness.as_ref().and_then(Brightness::percent),
            battery_saver: power::battery_saver(),
            minutes_left: power::battery()
                .filter(|battery| !battery.plugged)
                .and(power::minutes_left()),
            minutes_to_full: power::battery()
                .filter(|battery| battery.charging)
                .and(power::minutes_to_full()),
            mic_muted: sound.mic_muted,
            outputs: sound.outputs.iter().cloned().map(output_view).collect(),
            warm_screen: warm.is_on(),
        }
    }

    /// Sets the brightness; Windows' display page when the driver refuses.
    fn set_brightness(&self, percent: u8) {
        let done = self
            .brightness
            .as_ref()
            .is_some_and(|brightness| brightness.set(percent));
        if !done {
            open_page(SettingsPage::Display);
        }
    }
}

/// The battery or sound tile's two lines, read now and shown beside it:
/// the sound's by its own thread. With the bench build's sample tray, the
/// sample's (`bench::tray_note`).
fn show_note(
    tile: TrayTile,
    anchor: PxRect,
    asides: &mut Asides,
    hour12: bool,
    sampled: Option<&TrayView>,
) {
    #[cfg(feature = "bench")]
    if let Some(sample) = sampled {
        if let Some((title, detail)) = crate::bench::tray_note(sample, tile) {
            crate::flyout::show_note("sample", title, detail, anchor);
        }
        return;
    }
    #[cfg(not(feature = "bench"))]
    let _ = sampled;
    match tile {
        TrayTile::Battery => {
            let Some(battery) = power::battery() else {
                return;
            };
            let estimates = BatteryTime {
                left: power::minutes_left(),
                to_full: if battery.charging {
                    power::minutes_to_full()
                } else {
                    None
                },
                now: clock::minutes_now(),
                hour12,
                mode: power::mode(),
                saver: power::battery_saver(),
            };
            let (heading, detail) = notes::battery(battery, estimates);
            crate::flyout::show_note("battery", heading, detail, anchor);
        }
        TrayTile::Sound => {
            let now = Instant::now();
            asides.sound.ask(sound::Ask::Note(anchor, now), now);
        }
        TrayTile::Wifi | TrayTile::Clock => {}
    }
}

/// Switches a radio; Windows' page for it when that can't be done. The
/// Wi-Fi and Bluetooth widgets do so while the Control Center is closed.
fn switch_radio(radios: Option<&Radios>, kind: RadioKind, on: bool) {
    let done = radios.is_some_and(|radios| radios.set(kind, on));
    info!(?kind, on, done, "control: radio switched");
    if !done {
        open_page(match kind {
            RadioKind::Wifi => SettingsPage::Wifi,
            RadioKind::Bluetooth => SettingsPage::Bluetooth,
        });
    }
}

/// The Control Center's side of the thread: its readers while it watches
/// and what it was last told.
#[derive(Default)]
struct ControlCenter {
    readers: Option<Control>,
    shown: Option<ControlView>,
    /// It is to be read again.
    wanted: bool,
    /// Just opened: until then it waits for what sound's thread reads for
    /// it, to be drawn once with all of it.
    holds_until: Option<Instant>,
    /// The bench build's sample, shown in place of this PC's.
    #[cfg(feature = "bench")]
    sample: Option<ControlView>,
}

impl ControlCenter {
    /// Acts on a message.
    fn handle(&mut self, message: &Message, wakes: &Sender<Message>, now: Instant) {
        self.wanted |= match message {
            Message::WatchControl(true) => {
                if self.readers.is_none() {
                    self.readers = Some(Control::start(wakes));
                    self.holds_until = Some(now + SOUND_FOR_CONTROL);
                    info!("control: watching");
                }
                true
            }
            Message::WatchControl(false) => {
                if self.readers.take().is_some() {
                    info!("control: stopped watching");
                }
                true
            }
            Message::SetRadio(kind, on) => {
                if let Some(readers) = &self.readers {
                    switch_radio(readers.radios.as_ref(), *kind, *on);
                } else {
                    let radios = Radios::new(&wake(wakes, Message::Radios)).ok();
                    switch_radio(radios.as_ref(), *kind, *on);
                }
                false
            }
            Message::SetBrightness(percent) => {
                if let Some(readers) = &self.readers {
                    readers.set_brightness(*percent);
                }
                false
            }
            Message::SetWarm(_) => true,
            Message::Radios | Message::Brightness | Message::BatterySaver | Message::Power => {
                self.readers.is_some()
            }
            _ => false,
        };
    }

    /// Reads it all again if that is wanted, and tells the Control Center if it changed.
    /// While it is closed nothing is read and the last reading stays: the
    /// next open is drawn with it at once (docs/windows.md, Panels) and
    /// corrected in place when the fresh one comes.
    fn read(&mut self, app: &AppHandle, sound: &sound::Now, warm: &Warm, now: Instant) {
        if sound.watched || self.holds_until.is_some_and(|until| now >= until) {
            self.holds_until = None;
        }
        if !self.wanted || self.holds_until.is_some() {
            return;
        }
        self.wanted = false;
        let Some(fresh) = self
            .readers
            .as_ref()
            .map(|readers| readers.view(sound, warm))
        else {
            return;
        };
        #[cfg(feature = "bench")]
        let fresh = self.sample.clone().map_or(fresh, |sample| ControlView {
            warm_screen: warm.is_on(),
            ..sample
        });
        if self.shown.as_ref() != Some(&fresh) {
            self.shown = Some(fresh);
            publish_control(app, self.shown.as_ref());
        }
    }
}

/// How long the first drawing waits for sound and the network.
const FIRST: Duration = Duration::from_secs(2);
/// How long the Control Center, just opened, waits for the playback devices
/// and the microphone.
const SOUND_FOR_CONTROL: Duration = Duration::from_millis(250);

/// Sound's thread and the network's, and what sound's said last.
struct Asides {
    sound: Aside<sound::Ask>,
    network: Aside<connection::Ask>,
    heard: sound::Now,
}

impl Asides {
    /// Starts both.
    fn start(wakes: &Sender<Message>) -> Self {
        let tell = Mutex::new(wakes.clone());
        let sound = sound::aside(
            sound::Wakes {
                devices: wake(wakes, Message::Devices),
                volume: wake(wakes, Message::Volume),
                mic: wake(wakes, Message::Mic),
                service: wake(wakes, Message::SoundService),
            },
            move |answer, now| {
                if let Ok(tell) = tell.lock() {
                    let _ = tell.send(Message::Sound(answer, now));
                }
            },
        );
        let tell = Mutex::new(wakes.clone());
        let network = connection::aside(
            wake(wakes, Message::Wifi),
            wake(wakes, Message::WifiService),
            move |answer, now| {
                if let Ok(tell) = tell.lock() {
                    let _ = tell.send(Message::Network(answer, now));
                }
            },
        );
        let mut asides = Self {
            sound,
            network,
            heard: sound::Now::default(),
        };
        let now = Instant::now();
        asides.sound.begin([sound::Ask::Open], now);
        asides.network.begin([connection::Ask::Open], now);
        asides
    }

    /// Waits for the first word of both, so the tiles come at once. Not
    /// longer than [`FIRST`]: what is late is added when it comes. Returns
    /// what else was said meanwhile.
    fn first(&mut self, messages: &Receiver<Message>, view: &mut TrayView) -> Vec<Message> {
        let until = Instant::now() + FIRST;
        let (mut sound, mut network, mut others) = (false, false, Vec::new());
        while !(sound && network) {
            let left = until.saturating_duration_since(Instant::now());
            let Ok(message) = messages.recv_timeout(left) else {
                warn!(sound, network, "tray: ready without all of it");
                break;
            };
            match message {
                Message::Sound(..) => sound = true,
                Message::Network(..) => network = true,
                other => {
                    others.push(other);
                    continue;
                }
            }
            self.hear(&message, view, Instant::now());
        }
        others
    }

    /// Passes on what is theirs to do.
    fn ask(&mut self, message: &Message, watching: bool, now: Instant) {
        use sound::Ask;
        let ask = match message {
            Message::Devices => Ask::Devices,
            Message::Volume => Ask::Volume,
            Message::Mic => Ask::Mic,
            Message::SetVolume(percent) => Ask::SetVolume(*percent),
            Message::SetMuted(muted) => Ask::SetMuted(*muted),
            Message::SetOutput(id) => Ask::SetOutput(id.clone()),
            Message::SetMicMuted(muted) => Ask::SetMicMuted(*muted),
            Message::WatchControl(on) => Ask::Watch(*on),
            Message::SoundService => {
                info!("tray: Windows' sound service started or stopped");
                self.sound.service_came();
                return self.open_sound(watching, now);
            }
            Message::WifiService => {
                info!("tray: Windows' Wi-Fi service started or stopped");
                self.network.service_came();
                return self.network.begin([connection::Ask::Open], now);
            }
            Message::Wifi => return self.network.ask(connection::Ask::Read, now),
            _ => return,
        };
        self.sound.ask(ask, now);
    }

    fn open_sound(&mut self, watching: bool, now: Instant) {
        // A new thread doesn't know that the Control Center is open.
        let watch = watching.then_some(sound::Ask::Watch(true));
        self.sound
            .begin(watch.into_iter().chain([sound::Ask::Open]), now);
    }

    /// Takes what one of them says into `next`. Returns whether the Control
    /// Center shows some of it.
    fn hear(&mut self, message: &Message, next: &mut TrayView, now: Instant) -> bool {
        match message {
            Message::Sound(answer, said) if self.sound.heard(*answer, now) => {
                next.sound = said.sound.map(sound_view);
                let before = std::mem::replace(&mut self.heard, said.clone());
                before.outputs != said.outputs || before.mic_muted != said.mic_muted
            }
            Message::Network(answer, said) if self.network.heard(*answer, now) => {
                next.wifi = Some(wifi_view(said.clone()));
                false
            }
            _ => false,
        }
    }

    fn next(&self) -> Option<Instant> {
        self.sound
            .next()
            .into_iter()
            .chain(self.network.next())
            .min()
    }

    /// Gives up on one that doesn't answer, and tries again one that wasn't
    /// there. Returns whether the Control Center shows some of it.
    fn due(&mut self, next: &mut TrayView, watching: bool, now: Instant) -> bool {
        match self.network.due(now) {
            Due::Nothing => {}
            // What it said last stays: there is nothing better to say.
            Due::GaveUp => warn!("tray: the network doesn't answer, tried again later"),
            Due::TryAgain => self.network.begin([connection::Ask::Open], now),
        }
        match self.sound.due(now) {
            Due::Nothing => {}
            Due::GaveUp => {
                warn!("tray: sound doesn't answer, so no sound tile; tried again later");
                next.sound = None;
                self.heard = sound::Now::default();
                return true;
            }
            Due::TryAgain => self.open_sound(watching, now),
        }
        false
    }
}

/// The next messages: a burst (a slider drag, a dozen WLAN notifications)
/// is one turn. None by `until` is an empty one. `None` when nobody can send
/// any more.
fn wait(messages: &Receiver<Message>, until: Option<Instant>) -> Option<Vec<Message>> {
    let first = match until {
        None => messages.recv().ok()?,
        Some(until) => {
            match messages.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(first) => first,
                Err(RecvTimeoutError::Timeout) => return Some(Vec::new()),
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    };
    let mut batch = vec![first];
    batch.extend(messages.try_iter());
    Some(batch)
}

fn run(
    app: &AppHandle,
    wakes: &Sender<Message>,
    messages: &Receiver<Message>,
    saved: DockSettings,
) {
    let seconds = saved.clock_seconds;
    // SAFETY: this thread's first COM call; it stays initialised for the
    // thread's life.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let _power = PowerWatch::new(wake(wakes, Message::Power));
    let mut asides = Asides::start(wakes);
    let quiet = Quiet::start(wake(wakes, Message::Quiet));
    let mut warm = Warm::default();
    let mut view = TrayView {
        quiet: quiet.view(),
        order: order_view(saved.tray_order),
        ..read_all(seconds)
    };
    let mut batch = asides.first(messages, &mut view);
    #[cfg(feature = "bench")]
    let sample = crate::bench::tray_sample();
    #[cfg(feature = "bench")]
    if let Some(sample) = &sample {
        view.clone_from(sample);
        view.clock.seconds = seconds;
        view.quiet = quiet.view();
        view.order = order_view(saved.tray_order);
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
    #[cfg(not(feature = "bench"))]
    let mut control = ControlCenter::default();
    #[cfg(feature = "bench")]
    let mut control = ControlCenter {
        sample: crate::bench::control_sample(),
        ..ControlCenter::default()
    };
    #[cfg(feature = "bench")]
    let sampled = sample.as_ref();
    #[cfg(not(feature = "bench"))]
    let sampled: Option<&TrayView> = None;

    loop {
        let now = Instant::now();
        let mut next = view.clone();
        for message in &batch {
            let watching = control.readers.is_some();
            asides.ask(message, watching, now);
            control.wanted |= asides.hear(message, &mut next, now) && watching;
            match message {
                Message::Seconds(on) => next.clock.seconds = *on,
                Message::Order(order) => next.order = order_view(*order),
                Message::Tooltip(tile, anchor) => {
                    show_note(*tile, *anchor, &mut asides, view.clock.hour12, sampled);
                }
                _ => switch_own(message, &quiet, &mut warm),
            }
            control.handle(message, wakes, now);
        }
        let watching = control.readers.is_some();
        control.wanted |= asides.due(&mut next, watching, now) && watching;
        control.read(app, &asides.heard, &warm, now);
        next.quiet = quiet.view();
        reread(&mut next, &batch);
        #[cfg(feature = "bench")]
        if let Some(sample) = &sample {
            let (seconds, quiet, order) = (next.clock.seconds, next.quiet, next.order.clone());
            next.clone_from(sample);
            next.clock.seconds = seconds;
            next.quiet = quiet;
            next.order = order;
        }
        if next == view {
            // Nothing new to show. An ask of Kaleo's that changed nothing
            // Windows shows was still handed on: the moments hear that it
            // was, or they would wait for its answer (KD-106).
            crate::moments::quiet_changed(view.quiet);
        } else {
            debug!(?next, "tray: changed");
            log_change(&view, &next);
            view = next;
            publish(app, &view);
        }
        let until = asides.next().into_iter().chain(control.holds_until).min();
        match wait(messages, until) {
            Some(messages) => batch = messages,
            None => return,
        }
    }
}

/// Do Not Disturb and Warm screen: what Kaleo switches itself. Do Not
/// Disturb's own messages only ask its thread; `Message::Quiet` is that
/// thread's answer, read with `Quiet::view`.
fn switch_own(message: &Message, quiet: &Quiet, warm: &mut Warm) {
    match message {
        Message::WatchControl(true) => quiet.read(),
        Message::SetQuiet(on, origin) => {
            quiet.set(*on, *origin);
            if *origin == Origin::Auto {
                QUIET_ASKS_HANDED.fetch_add(1, Ordering::SeqCst);
            }
        }
        Message::SetWarm(on) => {
            warm.set(*on);
        }
        Message::SetWarmStrength(percent) => warm.set_strength(*percent),
        _ => {}
    }
}

/// Everything this thread reads itself, for the start.
fn read_all(seconds: bool) -> TrayView {
    TrayView {
        battery: battery_now(),
        wifi: None,
        sound: None,
        clock: clock_view(&clock::format(), seconds),
        week: week_now(),
        quiet: QuietView::default(),
        order: Vec::new(),
    }
}

/// Reads again each part a message in `batch` says changed.
fn reread(next: &mut TrayView, batch: &[Message]) {
    let has = |wanted: &[Message]| batch.iter().any(|message| wanted.contains(message));
    if has(&[Message::Power]) {
        next.battery = battery_now();
        crate::keep_awake::power_changed();
    }
    if has(&[Message::Settings]) {
        next.clock = clock_view(&clock::format(), next.clock.seconds);
        next.week = week_now();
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
            WifiView::Wired {
                link: WiredLink::Internet,
            } => "wired",
            WifiView::Wired { .. } => "wired, no internet",
            WifiView::Off => "off",
            WifiView::Disconnected => "disconnected",
            WifiView::Connecting => "connecting",
            WifiView::Connected { .. } => "connected",
            WifiView::Online { cellular: true } => "off, online by cellular",
            WifiView::Online { cellular: false } => "off, online another way",
        })
    };
    if wifi(before) != wifi(after) {
        info!(wifi = ?wifi(after), "tray: Wi-Fi changed");
    }
    let output = |view: &TrayView| view.sound.map(|sound| sound.headphones);
    if output(before) != output(after) {
        info!(headphones = ?output(after), "tray: playback device changed");
    }
    if before.order != after.order {
        info!(order = ?after.order, "tray: tiles reordered");
    }
    if before.quiet != after.quiet {
        info!(
            on = after.quiet.on,
            windows = after.quiet.windows,
            pending = after.quiet.pending,
            "tray: Do Not Disturb changed"
        );
        crate::local::quiet_until::heard(after.quiet.on, after.quiet.pending);
        crate::scenes::heard_quiet(after.quiet);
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
    crate::moments::quiet_changed(view.quiet);
    // Kaleo's own toasts wait while it is quiet.
    crate::notifications::set_quiet(view.quiet.on);
    if let Ok(mut current) = CURRENT.lock() {
        *current = Some(view.clone());
    }
    if let Err(err) = TrayChanged(view.clone()).emit(app) {
        warn!(%err, "tray: the dock was not told");
    }
}

fn publish_control(app: &AppHandle, view: Option<&ControlView>) {
    if let Ok(mut current) = CONTROL.lock() {
        current.clone_from(&view.cloned());
    }
    if let Err(err) = ControlChanged(view.cloned()).emit(app) {
        warn!(%err, "control: the Control Center was not told");
    }
}

pub fn radio_view(state: RadioState) -> RadioView {
    match state {
        RadioState::On => RadioView::On,
        RadioState::Off => RadioView::Off,
        RadioState::Disabled => RadioView::Disabled,
    }
}

fn output_view(device: OutputDevice) -> OutputView {
    OutputView {
        id: device.id,
        name: device.name,
        headphones: device.output == Output::Headphones,
        default: device.default,
    }
}

/// The battery tile now, also noted for the Battery widget's chart.
fn battery_now() -> Option<BatteryView> {
    let battery = power::battery();
    crate::widget_data::record_battery(battery);
    battery.map(battery_view)
}

fn battery_view(battery: Battery) -> BatteryView {
    BatteryView {
        percent: battery.percent,
        charging: battery.charging,
        plugged: battery.plugged,
    }
}

/// The network tile: what the PC is online with, as Windows shows it.
fn wifi_view(wifi: Wifi) -> WifiView {
    match wifi {
        Wifi::Wired { link } => WifiView::Wired {
            link: match link {
                Link::Internet => WiredLink::Internet,
                Link::Local => WiredLink::Local,
                Link::None => WiredLink::None,
            },
        },
        Wifi::Off => WifiView::Off,
        Wifi::Disconnected => WifiView::Disconnected,
        Wifi::Connecting => WifiView::Connecting,
        Wifi::Connected { name, signal } => WifiView::Connected {
            name,
            bars: signal.bars(),
        },
        Wifi::Online { cellular } => WifiView::Online { cellular },
    }
}

fn sound_view(sound: Sound) -> SoundView {
    SoundView {
        volume: sound.volume,
        muted: sound.muted,
        headphones: sound.output == Output::Headphones,
    }
}

fn week_now() -> WeekView {
    let calendar = desktop_layer::calendar();
    WeekView {
        first_day: calendar.first_day,
        first_week: calendar.first_week,
    }
}

fn clock_view(format: &ClockFormat, seconds: bool) -> ClockView {
    ClockView {
        locale: format.page_locale(),
        hour12: format.hour12,
        seconds,
    }
}
