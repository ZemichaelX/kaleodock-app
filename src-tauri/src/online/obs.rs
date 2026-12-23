//! OBS' commands: setting it up with its WebSocket password, one look at
//! OBS for the four OBS widgets, and the buttons they have. Nothing here
//! leaves this PC. No command hands the password to a page, and the
//! stream key is never read: `kaleo_core::online::obs`.

use kaleo_core::online::obs::Setup;
use kaleo_core::online::obs_service::{Account, Action, Failure, Obs, Recording, Status, Stream};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;
use tauri_specta::Event;

use super::ms;

/// Why setting up didn't work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ObsFailure {
    /// OBS isn't running, or its WebSocket server is off.
    NotReached,
    Password,
    /// Windows didn't keep the password.
    NotKept,
}

/// Where the connection stands: the widgets' Connect states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ObsAccount {
    Out {
        failure: Option<ObsFailure>,
    },
    Asking,
    In,
    /// OBS no longer takes the password.
    Ended,
}

impl From<Account> for ObsAccount {
    fn from(account: Account) -> Self {
        match account {
            Account::Out(failure) => Self::Out {
                failure: failure.map(|failure| match failure {
                    Failure::NotReached => ObsFailure::NotReached,
                    Failure::Password => ObsFailure::Password,
                    Failure::NotKept => ObsFailure::NotKept,
                }),
            },
            Account::Asking => Self::Asking,
            Account::In => Self::In,
            Account::Ended => Self::Ended,
        }
    }
}

/// OBS was set up, or no longer is.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct ObsAccountChanged(pub ObsAccount);

/// A button on an OBS widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ObsAction {
    EndStream,
    PauseRecording,
    ResumeRecording,
    StopRecording,
}

impl From<ObsAction> for Action {
    fn from(action: ObsAction) -> Self {
        match action {
            ObsAction::EndStream => Self::EndStream,
            ObsAction::PauseRecording => Self::PauseRecording,
            ObsAction::ResumeRecording => Self::ResumeRecording,
            ObsAction::StopRecording => Self::StopRecording,
        }
    }
}

/// OBS now.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ObsStatus {
    pub stream: Option<ObsStream>,
    pub recording: Option<ObsRecording>,
    /// The scene that is on.
    pub scene: Option<String>,
    /// "1080p 60".
    pub video: Option<String>,
    /// The bitrate it is set to; only in OBS' simple output mode.
    pub target_kbps: Option<u32>,
    /// "NVENC".
    pub encoder: Option<String>,
    /// "MKV".
    pub format: Option<String>,
    /// The letter of the disk recordings go to.
    pub disk: Option<String>,
    /// The longest stream so far, this one included; 0 before the first.
    pub longest_ms: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ObsStream {
    pub started_ms: f64,
    pub reconnecting: bool,
    pub kbps: u32,
    /// Every 10 seconds over the last 10 minutes, as far as was seen.
    pub curve: Vec<u32>,
    /// Frames the network, the encoder and the drawing were too slow for.
    pub network: u32,
    pub encoder: u32,
    pub render: u32,
    pub frames: u32,
    /// The network's in each of the last 30 minutes, this one last.
    pub drops: Vec<u32>,
    /// The share of the last minute's frames it dropped, 0 to 1.
    pub lately: f64,
    pub fps: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ObsRecording {
    /// The start, had it never paused.
    pub started_ms: f64,
    pub duration_ms: f64,
    pub paused: bool,
    pub bytes: f64,
    pub free_bytes: Option<f64>,
    /// The size of the disk it goes to.
    pub disk_bytes: Option<f64>,
}

#[expect(clippy::cast_precision_loss, reason = "exact to 9,007 TB")]
fn bytes(value: u64) -> f64 {
    value as f64
}

impl From<Stream> for ObsStream {
    fn from(stream: Stream) -> Self {
        Self {
            started_ms: ms(stream.started_ms),
            reconnecting: stream.reconnecting,
            kbps: stream.kbps,
            curve: stream.curve,
            network: stream.network,
            encoder: stream.encoder,
            render: stream.render,
            frames: stream.frames,
            drops: stream.drops,
            lately: stream.lately,
            fps: stream.fps,
        }
    }
}

impl From<Recording> for ObsRecording {
    fn from(recording: Recording) -> Self {
        Self {
            started_ms: ms(recording.started_ms),
            duration_ms: ms(recording.duration_ms),
            paused: recording.paused,
            bytes: bytes(recording.bytes),
            free_bytes: recording.free_bytes.map(bytes),
            disk_bytes: recording.disk_bytes.map(bytes),
        }
    }
}

impl From<Status> for ObsStatus {
    fn from(status: Status) -> Self {
        let Setup {
            video,
            target_kbps,
            encoder,
            format,
            disk,
        } = status.setup;
        Self {
            stream: status.stream.map(Into::into),
            recording: status.recording.map(Into::into),
            scene: status.scene,
            video,
            target_kbps,
            encoder,
            format,
            disk: disk.map(String::from),
            longest_ms: ms(status.longest_ms),
        }
    }
}

online_reading!(ObsReading, ObsStatus);

/// Runs `ask` off the UI, for OBS may take its time.
async fn asked<T: Send + 'static>(
    app: AppHandle,
    ask: impl FnOnce(&'static Obs) -> T + Send + 'static,
) -> Option<T> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || ask(dock::obs(app)))
            .await
            .ok()
    }
    #[cfg(not(windows))]
    {
        let _ = (app, ask);
        std::future::ready(None).await
    }
}

/// Whether OBS is set up. OBS isn't asked.
#[tauri::command]
#[specta::specta]
pub async fn obs_account(app: AppHandle) -> ObsAccount {
    asked(app, Obs::account)
        .await
        .map_or(ObsAccount::Out { failure: None }, Into::into)
}

/// Tries the WebSocket server's password on this PC, and keeps it in
/// Windows Credential Manager if OBS takes it. `ObsAccountChanged` follows.
#[tauri::command]
#[specta::specta]
pub async fn obs_connect(app: AppHandle, port: u16, password: String) {
    asked(app, move |obs| obs.connect(port, password)).await;
}

/// Forgets OBS: its password is deleted from this PC.
#[tauri::command]
#[specta::specta]
pub async fn obs_disconnect(app: AppHandle) {
    asked(app, Obs::disconnect).await;
}

/// The stream and the recording; OBS is asked at most every 2 seconds
/// while one is going, and every 5 while none is.
#[tauri::command]
#[specta::specta]
pub async fn obs_status(app: AppHandle) -> ObsReading {
    asked(app, |obs| ObsReading::of(obs.status(), Into::into))
        .await
        .unwrap_or(ObsReading::none())
}

/// Presses a button in OBS; whether OBS did it.
#[tauri::command]
#[specta::specta]
pub async fn obs_act(app: AppHandle, action: ObsAction) -> bool {
    asked(app, move |obs| obs.act(action.into()))
        .await
        .unwrap_or(false)
}

/// Whether a Live timer is out, seen or not: its streams are followed.
#[cfg(windows)]
pub fn follow(app: &AppHandle, wanted: bool) {
    handle(app.clone()).follow(wanted);
}

/// The user's OBS, for a widget with a link of its own
/// ([`Obs::link_for`]).
#[cfg(windows)]
pub fn handle(app: AppHandle) -> &'static Obs {
    dock::obs(app)
}

#[cfg(windows)]
mod dock {
    use std::sync::OnceLock;

    use kaleo_core::online::Host;
    use kaleo_core::online::obs_follow::Shelf;
    use kaleo_core::online::obs_service::Obs;
    use kaleo_core::online::windows::{CredentialManager, disk_size};
    use taskbar_guard::{atomic, paths};
    use tauri::AppHandle;
    use tauri_specta::Event;
    use tracing::warn;

    use super::super::parts;
    use super::ObsAccountChanged;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static OBS: Obs = Obs::new(&CredentialManager, &parts::Now, &Dock, disk_size, &File);

    pub fn obs(app: AppHandle) -> &'static Obs {
        let _ = APP.set(app);
        &OBS
    }

    /// `streams.json` in the app's folder.
    struct File;

    impl Shelf for File {
        fn read(&self) -> Option<String> {
            std::fs::read_to_string(paths::data_dir().join("streams.json")).ok()
        }

        fn write(&self, text: &str) {
            let file = paths::data_dir().join("streams.json");
            if let Err(err) = atomic::write(&file, text.as_bytes()) {
                warn!(%err, "online: the longest stream wasn't kept");
            }
        }
    }

    struct Dock;

    impl Host for Dock {
        fn open(&self, url: &str) {
            parts::open(url);
        }

        fn account_changed(&self) {
            if let Some(app) = APP.get() {
                let _ = ObsAccountChanged(OBS.account().into()).emit(app);
            }
        }

        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            parts::spawn(work);
        }
    }
}
