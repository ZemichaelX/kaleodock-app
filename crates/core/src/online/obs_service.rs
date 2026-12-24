//! The user's OBS, for the four OBS widgets: its password in Windows
//! Credential Manager, one connection for all of them, and one look at OBS
//! that they share. The connection opens when a widget asks and closes a
//! minute after the last one did. Live timer has one more of its own
//! ([`super::obs_follow`]).

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::account::Clock;
use super::desk::Reading;
use super::obs::{
    Ask, Link, Look, Output, Setup, Trouble, look_asks, read_look, read_setup, setup_asks,
};
use super::obs_follow::{Follower, Longest, Shelf};
use super::obs_track::{Sample, Track, rate};
use super::poll::{Health, early};
use super::{Host, Vault};

/// The entry in Credential Manager: `KaleoDock/obs/server`.
const ENTRY: &str = "obs/server";
/// How often OBS is looked at: while something is going, while nothing is,
/// and while it can't be reached.
const LIVE_MS: i64 = 2_000;
const IDLE_MS: i64 = 5_000;
const AWAY_MS: i64 = 10_000;
/// The connection closes this long after the last look.
const LEFT_MS: i64 = 60_000;
const CHECK_MS: i64 = 30_000;
/// A start time that moves less than this is the same start: OBS' own
/// clock runs a little beside the PC's.
const SAME_START_MS: i64 = 1_500;

/// Why setting up didn't work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// OBS isn't running, or its WebSocket server is off.
    NotReached,
    Password,
    /// Windows didn't keep the password.
    NotKept,
}

/// Where the connection stands: the widgets' Connect states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Account {
    Out(Option<Failure>),
    Asking,
    In,
    /// OBS no longer takes the password.
    Ended,
}

#[derive(Clone, Serialize, Deserialize)]
struct Server {
    port: u16,
    password: String,
}

/// What a widget can have OBS do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    EndStream,
    PauseRecording,
    ResumeRecording,
    StopRecording,
}

/// OBS as the widgets draw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub stream: Option<Stream>,
    pub recording: Option<Recording>,
    pub scene: Option<String>,
    pub setup: Setup,
    /// The longest stream so far, this one included; 0 before the first,
    /// None when its file can't be read.
    pub longest_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub started_ms: i64,
    pub reconnecting: bool,
    pub kbps: u32,
    /// Every 10 seconds over the last 10 minutes, as far as was seen.
    pub curve: Vec<u32>,
    /// Frames the network, the encoder and the drawing were too slow for.
    pub network: u32,
    pub encoder: u32,
    pub render: u32,
    pub frames: u32,
    /// The network's in each of the last 30 minutes.
    pub drops: Vec<u32>,
    /// The share of the last minute's frames it dropped, 0 to 1.
    pub lately: f64,
    pub fps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    /// The start, had it never paused.
    pub started_ms: i64,
    pub duration_ms: i64,
    pub paused: bool,
    pub bytes: u64,
    pub free_bytes: Option<u64>,
    /// The size of the disk it goes to.
    pub disk_bytes: Option<u64>,
}

/// A disk's size by its letter, from Windows.
pub type DiskSize = fn(char) -> Option<u64>;

struct State {
    account: Account,
    server: Option<Server>,
    /// Moves on with every connect and disconnect, so a slow answer to an
    /// earlier one is dropped.
    turn: u32,
    link: Option<Link>,
    closing: bool,
    asked_ms: i64,
    reading: Reading<Status>,
    setup: Option<Setup>,
    track: Track,
    /// The encoder's and the drawing's totals when this stream was first seen.
    lag: (u32, u32),
}

impl State {
    /// Forgets what was read, as when OBS closes or the user disconnects.
    fn clear(&mut self, health: Health) {
        self.reading = Reading {
            value: None,
            updated_ms: self.reading.updated_ms,
            health,
            next_ms: 0,
        };
        self.setup = None;
        self.track.clear();
        self.link = None;
    }
}

/// The user's OBS on this PC.
pub struct Obs {
    vault: &'static dyn Vault,
    pub(super) clock: &'static dyn Clock,
    pub(super) host: &'static dyn Host,
    disk_size: DiskSize,
    state: Mutex<Option<State>>,
    pub(super) longest: Longest,
    pub(super) follower: Follower,
}

impl Obs {
    #[must_use]
    pub const fn new(
        vault: &'static dyn Vault,
        clock: &'static dyn Clock,
        host: &'static dyn Host,
        disk_size: DiskSize,
        shelf: &'static dyn Shelf,
    ) -> Self {
        Self {
            vault,
            clock,
            host,
            disk_size,
            state: Mutex::new(None),
            longest: Longest::new(shelf),
            follower: Follower::new(),
        }
    }

    /// The state, read from Credential Manager the first time.
    fn with<T>(&self, work: impl FnOnce(&mut State) -> T) -> T {
        let mut guard: MutexGuard<'_, Option<State>> =
            self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let state = guard.get_or_insert_with(|| {
            let server: Option<Server> = self
                .vault
                .read(ENTRY)
                .and_then(|kept| serde_json::from_str(&kept).ok());
            State {
                account: if server.is_some() {
                    Account::In
                } else {
                    Account::Out(None)
                },
                server,
                turn: 0,
                link: None,
                closing: false,
                asked_ms: 0,
                reading: Reading {
                    value: None,
                    updated_ms: 0,
                    health: Health::Waiting,
                    next_ms: 0,
                },
                setup: None,
                track: Track::default(),
                lag: (0, 0),
            }
        });
        work(state)
    }

    #[must_use]
    pub fn account(&self) -> Account {
        self.with(|state| state.account)
    }

    /// Where OBS is, its password, and which connect they are from.
    pub(super) fn server(&self) -> Option<(u16, String, u32)> {
        self.with(|state| {
            let server = state.server.as_ref()?;
            (state.account == Account::In)
                .then(|| (server.port, server.password.clone(), state.turn))
        })
    }

    /// Whether connect `turn` is still the one: not once the user
    /// disconnects OBS or sets it up again. It may wait for a look at OBS.
    #[must_use]
    pub fn is_turn(&self, turn: u32) -> bool {
        self.with(|state| state.turn == turn)
    }

    /// One more connection to the user's OBS, for a widget that hears
    /// events ([`Link::next_event`]): `events` is the `eventSubscriptions`
    /// mask. With it comes the connect it is from: the caller lets go of it
    /// once [`Self::is_turn`] says no, and when nothing draws from it.
    ///
    /// It waits for OBS, so never on the app's own thread.
    pub fn link_for(&self, events: u32) -> Result<(Link, u32), Trouble> {
        let (port, password, turn) = self.server().ok_or(Trouble::NotReached)?;
        match Link::open_for(port, &password, events) {
            Ok(link) => Ok((link, turn)),
            Err(trouble) => {
                if trouble == Trouble::Password {
                    self.refused(turn);
                }
                Err(trouble)
            }
        }
    }

    /// OBS no longer takes the password of connect `turn`.
    pub(super) fn refused(&self, turn: u32) {
        let ended = self.with(|state| {
            let ended = state.turn == turn && state.account == Account::In;
            if ended {
                state.clear(Health::SignedOut);
                state.account = Account::Ended;
            }
            ended
        });
        if ended {
            self.host.account_changed();
        }
    }

    /// Tries the password, and keeps it if OBS takes it.
    pub fn connect(&'static self, port: u16, password: String) {
        let turn = self.with(|state| {
            if state.account == Account::Asking {
                return None;
            }
            state.account = Account::Asking;
            state.turn += 1;
            Some(state.turn)
        });
        let Some(turn) = turn else { return };
        self.host.account_changed();
        self.host.spawn(Box::new(move || {
            let opened = Link::open(port, &password);
            let mine = self.with(|state| {
                if state.turn != turn {
                    return false;
                }
                state.account = match opened {
                    Ok(link) => {
                        let server = Server { port, password };
                        let kept = serde_json::to_string(&server)
                            .is_ok_and(|secret| self.vault.write(ENTRY, &secret));
                        if kept {
                            state.clear(Health::Waiting);
                            state.server = Some(server);
                            state.link = Some(link);
                            state.asked_ms = self.clock.now_ms();
                            Account::In
                        } else {
                            link.close();
                            Account::Out(Some(Failure::NotKept))
                        }
                    }
                    Err(Trouble::NotReached) => Account::Out(Some(Failure::NotReached)),
                    Err(Trouble::Password) => Account::Out(Some(Failure::Password)),
                };
                true
            });
            if mine {
                self.close_when_left();
                self.follow_anew();
                self.host.account_changed();
            }
        }));
    }

    /// Stops a try, or forgets OBS and its password.
    pub fn disconnect(&'static self) {
        self.with(|state| {
            state.turn += 1;
            state.account = Account::Out(None);
            state.server = None;
            if let Some(link) = state.link.take() {
                link.close();
            }
            state.clear(Health::Waiting);
            self.vault.remove(ENTRY);
        });
        self.follow_anew();
        self.host.account_changed();
    }

    /// OBS now, or as it was a moment ago when another widget just asked.
    pub fn status(&'static self) -> Reading<Status> {
        let (reading, ended) = self.with(|state| {
            let now = self.clock.now_ms();
            let asked_ms = std::mem::replace(&mut state.asked_ms, now);
            if state.account != Account::In {
                let mut reading = state.reading.clone();
                reading.health = Health::SignedOut;
                return (reading, false);
            }
            if early(now, asked_ms, state.reading.next_ms) {
                return (state.reading.clone(), false);
            }
            let ended = match self.look(state, now) {
                Ok(()) => false,
                Err(Trouble::NotReached) => {
                    state.clear(Health::Offline);
                    state.reading.next_ms = now + AWAY_MS;
                    false
                }
                Err(Trouble::Password) => {
                    state.clear(Health::SignedOut);
                    state.account = Account::Ended;
                    true
                }
            };
            (state.reading.clone(), ended)
        });
        if ended {
            self.host.account_changed();
        }
        self.close_when_left();
        reading
    }

    /// Has OBS do something; whether it did.
    pub fn act(&'static self, action: Action) -> bool {
        let ask: Ask = match action {
            Action::EndStream => ("StopStream", Value::Null),
            Action::PauseRecording => ("PauseRecord", Value::Null),
            Action::ResumeRecording => ("ResumeRecord", Value::Null),
            Action::StopRecording => ("StopRecord", Value::Null),
        };
        let done = self.with(|state| {
            let now = self.clock.now_ms();
            state.asked_ms = now;
            if state.account != Account::In {
                return false;
            }
            let answers = Self::ask(state, &[ask]);
            if answers.is_err() {
                state.link = None;
            }
            // The next look is at once: something changed.
            state.reading.next_ms = 0;
            answers.is_ok_and(|answers| answers.iter().all(Option::is_some))
        });
        self.close_when_left();
        done
    }

    fn ask(state: &mut State, asks: &[Ask]) -> Result<Vec<Option<Value>>, Trouble> {
        if state.link.is_none() {
            let server = state.server.as_ref().ok_or(Trouble::NotReached)?;
            state.link = Some(Link::open(server.port, &server.password)?);
        }
        match state.link.as_mut() {
            Some(link) => link.ask(asks),
            None => Err(Trouble::NotReached),
        }
    }

    fn look(&self, state: &mut State, now: i64) -> Result<(), Trouble> {
        let was_open = state.link.is_some();
        let was_away = state.reading.health != Health::Good;
        let answers = match Self::ask(state, &look_asks()) {
            // OBS was closed and opened since the last look: once more.
            Err(Trouble::NotReached) if was_open => {
                state.link = None;
                Self::ask(state, &look_asks())?
            }
            other => other?,
        };
        let Some(look) = read_look(&answers) else {
            // OBS is still starting.
            state.reading.health = Health::Waiting;
            state.reading.next_ms = now + LIVE_MS;
            return Ok(());
        };
        if was_away {
            self.follower.found();
        }
        let before = state.reading.value.take();
        let began = |was: bool, is: bool| is && !was;
        let new = began(
            before.as_ref().is_some_and(|was| was.stream.is_some()),
            look.stream.is_some(),
        ) || began(
            before.as_ref().is_some_and(|was| was.recording.is_some()),
            look.recording.is_some(),
        );
        if new || state.setup.is_none() {
            state.setup = Some(read_setup(&Self::ask(state, &setup_asks())?));
        }
        let setup = state.setup.clone().unwrap_or_default();
        let going = look.stream.is_some() || look.recording.is_some();
        let stream = look.stream.map(|output| {
            let was = before.as_ref().and_then(|was| was.stream.as_ref());
            Self::stream(state, &look, output, was, now)
        });
        let recording = look.recording.map(|output| {
            let was = before.as_ref().and_then(|was| was.recording.as_ref());
            Recording {
                started_ms: start(now, output, was.map(|was| was.started_ms)),
                duration_ms: output.duration_ms,
                paused: output.paused,
                bytes: output.bytes,
                free_bytes: look.free_bytes,
                disk_bytes: setup.disk.and_then(self.disk_size),
            }
        });
        if let Some(stream) = &stream {
            self.longest.going(now - stream.started_ms);
        }
        state.reading = Reading {
            value: Some(Status {
                stream,
                recording,
                scene: look.scene,
                setup,
                longest_ms: self.longest.ms(),
            }),
            updated_ms: now,
            health: Health::Good,
            next_ms: now + if going { LIVE_MS } else { IDLE_MS },
        };
        Ok(())
    }

    fn stream(
        state: &mut State,
        look: &Look,
        output: Output,
        was: Option<&Stream>,
        now: i64,
    ) -> Stream {
        let started_ms = start(now, output, was.map(|was| was.started_ms));
        // OBS counts these two since it started. A stream seen from its
        // start counts from there; one that was already going, from OBS'.
        let fresh = output.duration_ms < 2 * IDLE_MS;
        if was.is_none_or(|was| output.frames < was.frames) {
            state.track.clear();
            state.lag = if fresh {
                (look.encoder_lag, look.render_lag)
            } else {
                (0, 0)
            };
        }
        state.track.add(Sample {
            at_ms: now,
            bytes: output.bytes,
            skipped: output.skipped,
            frames: output.frames,
        });
        #[expect(clippy::cast_precision_loss, reason = "an average needs no 53rd bit")]
        let average = || rate(0, output.duration_ms, output.bytes as f64);
        Stream {
            started_ms,
            reconnecting: output.reconnecting,
            kbps: state.track.kbps().or_else(average).unwrap_or(0),
            curve: state.track.curve(),
            network: output.skipped,
            encoder: look.encoder_lag.saturating_sub(state.lag.0),
            render: look.render_lag.saturating_sub(state.lag.1),
            frames: output.frames,
            drops: state.track.drops(),
            lately: state.track.lately(),
            fps: look.fps,
        }
    }

    /// A thread that lets go of OBS once no widget asks any more. At most
    /// one, and only while there is a connection.
    fn close_when_left(&'static self) {
        let start = self.with(|state| {
            let start = state.link.is_some() && !state.closing;
            state.closing |= start;
            start
        });
        if !start {
            return;
        }
        self.host.spawn(Box::new(move || {
            loop {
                self.clock.sleep_ms(CHECK_MS);
                let gone = self.with(|state| {
                    // Before it, too: the PC's clock was put back.
                    let since = self.clock.now_ms() - state.asked_ms;
                    let left = !(0..LEFT_MS).contains(&since);
                    if left && let Some(link) = state.link.take() {
                        link.close();
                    }
                    state.closing = state.link.is_some();
                    !state.closing
                });
                if gone {
                    return;
                }
            }
        }));
    }
}

/// When an output started, held still while it is the same one.
fn start(now: i64, output: Output, was: Option<i64>) -> i64 {
    let started = now - output.duration_ms;
    was.filter(|was| (was - started).abs() < SAME_START_MS)
        .unwrap_or(started)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
    use std::sync::mpsc;

    use serde_json::json;
    use tungstenite::Message;
    use tungstenite::protocol::CloseFrame;
    use tungstenite::protocol::frame::coding::CloseCode;

    use super::*;

    const NOW: i64 = 1_797_886_740_000;
    const PASSWORD: &str = "supersecretpassword";
    const SALT: &str = "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=";
    const CHALLENGE: &str = "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=";
    /// The protocol guide's own answer to those three.
    const PROOF: &str = "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=";

    /// obs-websocket's `InputVolumeMeters` and `Inputs`.
    const LEVELS: u32 = 1 << 16 | 1 << 3;

    /// A stand-in for OBS on this PC, answering as the protocol says.
    #[derive(Default)]
    struct Fake {
        answers: Mutex<HashMap<String, Value>>,
        asked: Mutex<Vec<String>>,
        clients: AtomicU32,
        proof: Mutex<Option<&'static str>>,
        /// What the one that follows the stream is sent.
        followers: Mutex<Vec<mpsc::Sender<Value>>>,
        /// It doesn't answer a goodbye.
        hung: AtomicBool,
        goodbyes: AtomicU32,
    }

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl Fake {
        fn set(&self, kind: &str, answer: Value) {
            lock(&self.answers).insert(kind.into(), answer);
        }

        fn times(&self, kind: &str) -> usize {
            lock(&self.asked)
                .iter()
                .filter(|asked| *asked == kind)
                .count()
        }

        fn serve(&self, stream: std::net::TcpStream) -> Option<()> {
            let mut socket = tungstenite::accept(stream).ok()?;
            let say = |value: Value| Message::text(value.to_string());
            socket
                .send(say(json!({ "op": 0, "d": {
                    "obsWebSocketVersion": "5.5.2", "rpcVersion": 1,
                    "authentication": { "challenge": CHALLENGE, "salt": SALT },
                } })))
                .ok()?;
            let hello: Value = serde_json::from_str(socket.read().ok()?.to_text().ok()?).ok()?;
            assert_eq!(hello["op"], 1);
            // The stream's own events are only for Live timer, the levels
            // and the inputs only for a link of their own.
            let events = &hello["d"]["eventSubscriptions"];
            let follows = *events != 0;
            assert!(!follows || *events == 64 || *events == LEVELS);
            if hello["d"]["authentication"].as_str() != *lock(&self.proof) {
                let _ = socket.close(Some(CloseFrame {
                    code: CloseCode::from(4009),
                    reason: "Authentication failed.".into(),
                }));
                while socket.read().is_ok() {}
                return None;
            }
            self.clients.fetch_add(1, Ordering::SeqCst);
            socket
                .send(say(json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } })))
                .ok()?;
            while let Ok(message) = socket.read() {
                let Ok(asked) = serde_json::from_str::<Value>(message.to_text().unwrap_or(""))
                else {
                    continue;
                };
                let results: Vec<Value> = asked["d"]["requests"]
                    .as_array()?
                    .iter()
                    .map(|request| self.answer(request))
                    .collect();
                socket
                    .send(say(json!({ "op": 9, "d": {
                        "requestId": asked["d"]["requestId"], "results": results,
                    } })))
                    .ok()?;
                if follows {
                    let (send, events) = mpsc::channel();
                    lock(&self.followers).push(send);
                    return self.tell(socket, &events);
                }
            }
            self.clients.fetch_sub(1, Ordering::SeqCst);
            None
        }

        /// Tells a follower what happens. Closes when it says goodbye, and
        /// not when it only stops sending, or when the test does.
        fn tell(
            &self,
            mut socket: tungstenite::WebSocket<std::net::TcpStream>,
            events: &mpsc::Receiver<Value>,
        ) -> Option<()> {
            socket.get_ref().set_nonblocking(true).ok()?;
            let mut left = false;
            loop {
                match events.recv_timeout(std::time::Duration::from_millis(5)) {
                    Ok(event) => socket.send(Message::text(event.to_string())).ok()?,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                }
                // Reading on would send the answer to a goodbye.
                if !left && matches!(socket.read(), Ok(Message::Close(_))) {
                    left = true;
                    self.goodbyes.fetch_add(1, Ordering::SeqCst);
                    if !self.hung.load(Ordering::SeqCst) {
                        let _ = socket.flush();
                        return None;
                    }
                }
            }
        }

        fn answer(&self, request: &Value) -> Value {
            let kind = request["requestType"].as_str().unwrap_or("").to_owned();
            lock(&self.asked).push(kind.clone());
            let name = request["requestData"]["parameterName"]
                .as_str()
                .unwrap_or("");
            let data = lock(&self.answers).get(&format!("{kind}{name}")).cloned();
            json!({
                "requestType": kind,
                "requestStatus": { "result": data.is_some(), "code": if data.is_some() { 100 } else { 207 } },
                "responseData": data,
            })
        }
    }

    #[derive(Default)]
    struct Safe(Mutex<HashMap<String, String>>);

    impl Vault for Safe {
        fn read(&self, name: &str) -> Option<String> {
            lock(&self.0).get(name).cloned()
        }
        fn write(&self, name: &str, secret: &str) -> bool {
            lock(&self.0).insert(name.into(), secret.into());
            true
        }
        fn remove(&self, name: &str) {
            lock(&self.0).remove(name);
        }
    }

    struct Hands(AtomicI64);

    impl Clock for Hands {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, ms: i64) {
            self.0.fetch_add(ms, Ordering::SeqCst);
        }
    }

    /// Threads wait until the test runs them.
    #[derive(Default)]
    struct Dock {
        work: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
        changes: AtomicU32,
    }

    impl Host for Dock {
        fn open(&self, _: &str) {}
        fn account_changed(&self) {
            self.changes.fetch_add(1, Ordering::SeqCst);
        }
        fn spawn(&self, work: Box<dyn FnOnce() + Send>) {
            lock(&self.work).push(work);
        }
    }

    impl Dock {
        /// Runs the work that waits now; whether there was any.
        fn run(&self) -> bool {
            let work = std::mem::take(&mut *lock(&self.work));
            let any = !work.is_empty();
            for work in work {
                work();
            }
            any
        }
    }

    struct Bench {
        obs: &'static Obs,
        fake: Arc<Fake>,
        port: u16,
        clock: &'static Hands,
        dock: &'static Dock,
        safe: &'static Safe,
        paper: &'static Paper,
    }

    /// The file the longest stream is in, in a folder of its own.
    struct Paper(tempfile::TempDir);

    impl Shelf for Paper {
        fn file(&self) -> std::path::PathBuf {
            self.0.path().join("streams.json")
        }
    }

    impl Bench {
        fn pass(&self, ms: i64) {
            self.clock.sleep_ms(ms);
        }

        /// The stand-in counts its clients on another thread.
        fn clients_become(&self, count: u32) -> bool {
            (0..200).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(5));
                self.fake.clients.load(Ordering::SeqCst) == count
            })
        }
    }

    fn output(active: bool, seconds: u64) -> Value {
        json!({
            "outputActive": active, "outputReconnecting": false, "outputPaused": false,
            "outputDuration": seconds * 1000, "outputBytes": seconds * 727_500,
            "outputSkippedFrames": 38, "outputTotalFrames": seconds * 60,
        })
    }

    fn bench() -> std::io::Result<Bench> {
        let fake = Arc::new(Fake::default());
        *lock(&fake.proof) = Some(PROOF);
        fake.set("GetStreamStatus", output(false, 0));
        fake.set("GetRecordStatus", output(false, 0));
        fake.set(
            "GetStats",
            json!({ "outputSkippedFrames": 5, "renderSkippedFrames": 7, "activeFps": 59.97,
                "availableDiskSpace": 217_088.0 }),
        );
        fake.set("GetCurrentProgramScene", json!({ "sceneName": "Gameplay" }));
        fake.set(
            "GetVideoSettings",
            json!({ "outputHeight": 1080, "fpsNumerator": 60, "fpsDenominator": 1 }),
        );
        fake.set(
            "GetRecordDirectory",
            json!({ "recordDirectory": "C:/Videos" }),
        );
        for (name, value) in [
            ("Mode", "Simple"),
            ("VBitrate", "6000"),
            ("StreamEncoder", "nvenc"),
        ] {
            fake.set(
                &format!("GetProfileParameter{name}"),
                json!({ "parameterValue": value }),
            );
        }
        fake.set(
            "GetProfileParameterRecFormat2",
            json!({ "parameterValue": "mkv" }),
        );
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let server = Arc::clone(&fake);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = Arc::clone(&server);
                std::thread::spawn(move || server.serve(stream));
            }
        });
        let clock: &'static Hands = Box::leak(Box::new(Hands(AtomicI64::new(NOW))));
        let dock: &'static Dock = Box::leak(Box::default());
        let safe: &'static Safe = Box::leak(Box::default());
        let paper: &'static Paper = Box::leak(Box::new(Paper(tempfile::tempdir()?)));
        let disk_size: DiskSize = |letter| (letter == 'C').then_some(1_000_000);
        let obs = Box::leak(Box::new(Obs::new(safe, clock, dock, disk_size, paper)));
        Ok(Bench {
            obs,
            fake,
            port,
            clock,
            dock,
            safe,
            paper,
        })
    }

    fn other(trouble: Trouble) -> std::io::Error {
        std::io::Error::other(format!("{trouble:?}"))
    }

    fn set_up() -> std::io::Result<Bench> {
        let bench = bench()?;
        bench.obs.connect(bench.port, PASSWORD.into());
        assert_eq!(bench.obs.account(), Account::Asking);
        bench.dock.run();
        assert_eq!(bench.obs.account(), Account::In);
        Ok(bench)
    }

    #[test]
    fn nothing_from_obs_is_logged() {
        // A scene's name is the user's own: it is drawn, never written down.
        for source in [
            include_str!("obs.rs"),
            include_str!("obs_follow.rs"),
            include_str!("obs_service.rs"),
            include_str!("obs_track.rs"),
        ] {
            let code = source.split("mod tests").next().unwrap_or_default();
            for word in ["tracing", "println!", "dbg!"] {
                assert!(!code.contains(word), "{word}");
            }
        }
    }

    #[test]
    fn a_right_password_is_kept_and_a_wrong_one_is_not() -> std::io::Result<()> {
        let bench = bench()?;
        assert_eq!(bench.obs.account(), Account::Out(None));
        assert_eq!(bench.obs.status().health, Health::SignedOut);
        bench.obs.connect(bench.port, "wrong".into());
        bench.dock.run();
        assert_eq!(bench.obs.account(), Account::Out(Some(Failure::Password)));
        assert!(lock(&bench.safe.0).is_empty());
        bench.obs.connect(bench.port, PASSWORD.into());
        bench.dock.run();
        assert_eq!(bench.obs.account(), Account::In);
        assert!(lock(&bench.safe.0).contains_key("obs/server"));
        assert_eq!(bench.dock.changes.load(Ordering::SeqCst), 4);
        bench.obs.disconnect();
        assert!(lock(&bench.safe.0).is_empty());
        assert_eq!(bench.obs.account(), Account::Out(None));
        assert!(bench.clients_become(0));
        Ok(())
    }

    #[test]
    fn a_link_of_its_own_hears_events_until_obs_is_let_go_of() -> std::io::Result<()> {
        let bench = set_up()?;
        bench
            .fake
            .set("GetInputMute", json!({ "inputMuted": false }));
        let (mut link, turn) = bench.obs.link_for(LEVELS).map_err(other)?;
        // Beside the widgets' own link.
        assert!(bench.clients_become(2));
        let mute = link.ask(&[("GetInputMute", json!({ "inputName": "Mic" }))]);
        assert_eq!(mute, Ok(vec![Some(json!({ "inputMuted": false }))]));
        assert!((0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            !lock(&bench.fake.followers).is_empty()
        }));
        let levels =
            json!({ "inputs": [{ "inputName": "Mic", "inputLevelsMul": [[0.1, 0.2, 0.2]] }] });
        for follower in lock(&bench.fake.followers).iter() {
            let event = json!({ "eventType": "InputVolumeMeters", "eventIntent": 1 << 16, "eventData": levels });
            let _ = follower.send(json!({ "op": 5, "d": event }));
        }
        assert_eq!(link.next_event(), Ok(("InputVolumeMeters".into(), levels)));
        assert!(bench.obs.is_turn(turn));
        bench.obs.disconnect();
        assert!(!bench.obs.is_turn(turn));
        assert!(matches!(
            bench.obs.link_for(LEVELS),
            Err(Trouble::NotReached)
        ));
        Ok(())
    }

    #[test]
    fn a_link_of_its_own_says_when_the_password_is_no_longer_taken() -> std::io::Result<()> {
        let bench = set_up()?;
        let changes = bench.dock.changes.load(Ordering::SeqCst);
        *lock(&bench.fake.proof) = Some("another");
        assert!(matches!(bench.obs.link_for(LEVELS), Err(Trouble::Password)));
        assert_eq!(bench.obs.account(), Account::Ended);
        assert_eq!(bench.dock.changes.load(Ordering::SeqCst), changes + 1);
        Ok(())
    }

    #[test]
    fn with_no_obs_it_says_so_and_a_stopped_try_stays_stopped() -> std::io::Result<()> {
        let bench = bench()?;
        // A port that was just let go of, so nothing listens there.
        let free = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        bench.obs.connect(free, PASSWORD.into());
        bench.dock.run();
        assert_eq!(bench.obs.account(), Account::Out(Some(Failure::NotReached)));
        bench.obs.connect(bench.port, PASSWORD.into());
        bench.obs.disconnect();
        bench.dock.run();
        assert_eq!(bench.obs.account(), Account::Out(None));
        assert!(lock(&bench.safe.0).is_empty());
        Ok(())
    }

    #[test]
    fn an_idle_obs_is_looked_at_every_five_seconds_by_all_widgets_together() -> std::io::Result<()>
    {
        let bench = set_up()?;
        let first = bench.obs.status();
        assert_eq!(first.health, Health::Good);
        assert_eq!(first.next_ms, NOW + IDLE_MS);
        assert!(first.value.is_some_and(|status| status.stream.is_none()
            && status.recording.is_none()
            && status.scene.as_deref() == Some("Gameplay")));
        bench.obs.status();
        assert_eq!(bench.fake.times("GetStreamStatus"), 1);
        bench.pass(IDLE_MS);
        bench.obs.status();
        assert_eq!(bench.fake.times("GetStreamStatus"), 2);
        assert_eq!(bench.fake.times("GetVideoSettings"), 1);
        // The stream key is in this answer, so it is never asked for.
        assert_eq!(bench.fake.times("GetStreamServiceSettings"), 0);
        // The PC's clock was put back: at once, and then at its pace again.
        bench.pass(-3 * 3_600_000);
        bench.obs.status();
        bench.obs.status();
        assert_eq!(bench.fake.times("GetStreamStatus"), 3);
        Ok(())
    }

    #[test]
    fn a_stream_is_timed_and_measured_from_its_own_start() -> std::io::Result<()> {
        let bench = set_up()?;
        bench.obs.status();
        bench.pass(IDLE_MS);
        bench.fake.set("GetStreamStatus", output(true, 4));
        let read = || bench.obs.status().value.and_then(|status| status.stream);
        let Some(first) = read() else {
            return Err(std::io::Error::other("no stream"));
        };
        assert_eq!(first.started_ms, NOW + IDLE_MS - 4000);
        assert_eq!((first.kbps, first.fps), (5820, 60));
        // What OBS had skipped before the stream isn't the stream's.
        assert_eq!((first.network, first.encoder, first.render), (38, 0, 0));
        bench.pass(LIVE_MS + 40);
        bench.fake.set("GetStreamStatus", output(true, 6));
        let Some(next) = read() else {
            return Err(std::io::Error::other("no stream"));
        };
        assert_eq!(next.started_ms, first.started_ms, "the clock holds still");
        assert_eq!(next.frames, 360);
        assert_eq!(bench.fake.times("GetVideoSettings"), 2);
        Ok(())
    }

    #[test]
    fn a_recording_knows_its_disk() -> std::io::Result<()> {
        let bench = set_up()?;
        bench.fake.set("GetRecordStatus", output(true, 60));
        let status = bench.obs.status();
        assert_eq!(status.next_ms, NOW + LIVE_MS);
        let recording = status.value.and_then(|status| status.recording);
        assert_eq!(
            recording,
            Some(Recording {
                started_ms: NOW - 60_000,
                duration_ms: 60_000,
                paused: false,
                bytes: 43_650_000,
                free_bytes: Some(212 << 30),
                disk_bytes: Some(1_000_000),
            })
        );
        Ok(())
    }

    #[test]
    fn a_press_reaches_obs_and_the_next_look_is_at_once() -> std::io::Result<()> {
        let bench = set_up()?;
        bench.obs.status();
        assert!(!bench.obs.act(Action::PauseRecording), "OBS said no");
        bench
            .fake
            .set("StopRecord", json!({ "outputPath": "C:/Videos/a.mkv" }));
        assert!(bench.obs.act(Action::StopRecording));
        bench.obs.status();
        assert_eq!(bench.fake.times("GetStreamStatus"), 2);
        Ok(())
    }

    #[test]
    fn a_new_password_in_obs_ends_it() -> std::io::Result<()> {
        let bench = set_up()?;
        bench.obs.status();
        *lock(&bench.fake.proof) = Some("other");
        bench.dock.run();
        assert!(bench.clients_become(0), "let go of a minute later");
        assert_eq!(bench.obs.status().health, Health::SignedOut);
        assert_eq!(bench.obs.account(), Account::Ended);
        let asked = lock(&bench.fake.asked).len();
        bench.pass(LEFT_MS);
        bench.obs.status();
        assert_eq!(lock(&bench.fake.asked).len(), asked);
        Ok(())
    }

    #[test]
    fn obs_starting_up_is_waited_for() -> std::io::Result<()> {
        let bench = set_up()?;
        lock(&bench.fake.answers).remove("GetStreamStatus");
        let status = bench.obs.status();
        assert_eq!((status.health, status.value), (Health::Waiting, None));
        assert_eq!(status.next_ms, NOW + LIVE_MS);
        Ok(())
    }

    impl Bench {
        /// A Live timer is out: its thread runs beside the test.
        fn follow(&self) {
            self.obs.follow(true);
            self.start();
        }

        /// Starts the thread that was asked for last. Only that one: the
        /// one that lets go of the widgets' connection moves the clock on
        /// as it sleeps.
        fn start(&self) {
            let work = lock(&self.dock.work).pop();
            assert!(work.is_some());
            if let Some(work) = work {
                std::thread::spawn(work);
            }
        }

        fn soon(what: impl Fn() -> bool) -> bool {
            (0..400).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(5));
                what()
            })
        }

        fn followed(&self, times: usize) -> bool {
            Self::soon(|| lock(&self.fake.followers).len() == times)
        }

        fn says(&self, state: &str) {
            let turns = || self.obs.follower.turns.load(Ordering::SeqCst);
            let before = turns();
            let is_turn = matches!(state, "STARTED" | "STOPPED");
            let state = format!("OBS_WEBSOCKET_OUTPUT_{state}");
            let event = json!({ "op": 5, "d": {
                "eventType": "StreamStateChanged", "eventIntent": 64,
                "eventData": { "outputActive": state.ends_with("STARTED"), "outputState": state },
            } });
            if let Some(follower) = lock(&self.fake.followers).last() {
                assert!(follower.send(event).is_ok());
            }
            // Heard before the clock moves on, however slow this PC is. The
            // others change nothing, and come before the next in any case.
            assert!(!is_turn || Self::soon(|| turns() > before));
        }

        fn kept(&self, longest_ms: i64) -> bool {
            let text = format!("{{\"longestMs\":{longest_ms}}}");
            Self::soon(|| std::fs::read_to_string(self.paper.file()).is_ok_and(|kept| kept == text))
        }
    }

    #[test]
    fn a_stream_nobody_sees_is_still_the_longest() -> std::io::Result<()> {
        let bench = set_up()?;
        bench.follow();
        assert!(bench.followed(1));
        // The desktop is covered: no widget asks anything from here.
        let asked = lock(&bench.fake.asked).len();
        bench.says("STARTING");
        bench.says("STARTED");
        bench.pass(50 * 60_000);
        bench.says("RECONNECTING");
        bench.says("RECONNECTED");
        bench.pass(34 * 60_000);
        bench.says("STOPPING");
        bench.says("STOPPED");
        assert!(bench.kept(84 * 60_000));
        assert_eq!(lock(&bench.fake.asked).len(), asked, "events only");
        // A shorter one doesn't replace it, and the next one shows it.
        bench.says("STARTED");
        bench.pass(60_000);
        bench.says("STOPPED");
        bench.fake.set("GetStreamStatus", output(true, 120));
        let status = bench.obs.status().value;
        assert_eq!(
            status.and_then(|status| status.longest_ms),
            Some(84 * 60_000)
        );
        Ok(())
    }

    /// Streams `minutes` long, one that starts and ends unseen.
    fn stream(bench: &Bench, minutes: i64) {
        bench.says("STARTED");
        bench.pass(minutes * 60_000);
        bench.says("STOPPED");
    }

    /// KD-092: held at the first look, the user's longest stream counted as
    /// none, and the next stream wrote over it.
    #[test]
    fn a_held_file_is_said_to_be_and_never_written_over() -> std::io::Result<()> {
        let bench = set_up()?;
        let file = bench.paper.file();
        let theirs = br#"{"longestMs":60000}"#;
        // A folder can't be read either, on any system.
        std::fs::create_dir(&file)?;
        assert_eq!(bench.obs.longest.ms(), None);
        std::fs::remove_dir(&file)?;
        std::fs::write(&file, theirs)?;
        bench.follow();
        assert!(bench.followed(1));
        stream(&bench, 84);
        assert!(!bench.kept(84 * 60_000));
        assert_eq!(std::fs::read(&file)?, theirs);
        let longest = bench.obs.status().value.map(|status| status.longest_ms);
        assert_eq!(longest, Some(None));
        Ok(())
    }

    #[test]
    fn a_damaged_file_is_kept_as_a_copy_before_a_new_one() -> std::io::Result<()> {
        let bench = set_up()?;
        let cut = br#"{"longestMs":60"#;
        std::fs::write(bench.paper.file(), cut)?;
        bench.follow();
        assert!(bench.followed(1));
        stream(&bench, 84);
        assert!(bench.kept(84 * 60_000));
        let copies: Vec<_> = std::fs::read_dir(bench.paper.0.path())?
            .flatten()
            .filter(|one| one.file_name().to_string_lossy().contains(".corrupt-"))
            .collect();
        assert_eq!(copies.len(), 1);
        assert_eq!(std::fs::read(copies[0].path())?, cut);
        Ok(())
    }

    #[test]
    fn a_stream_found_going_counts_from_its_start_until_obs_closes() -> std::io::Result<()> {
        let bench = set_up()?;
        bench.fake.set("GetStreamStatus", output(true, 600));
        bench.follow();
        assert!(bench.followed(1));
        assert!(bench.kept(600_000));
        bench.pass(60_000);
        lock(&bench.fake.followers).clear();
        assert!(bench.kept(660_000));
        // A widget that finds OBS open again has it followed at once.
        bench.fake.set("GetStreamStatus", output(false, 0));
        let free = bench.obs.status();
        assert_eq!(free.health, Health::Good);
        assert!(bench.followed(1));
        Ok(())
    }

    #[test]
    fn nothing_is_followed_without_a_live_timer_or_without_obs() -> std::io::Result<()> {
        let bench = set_up()?;
        bench.obs.follow(false);
        assert!(lock(&bench.fake.followers).is_empty());
        bench.follow();
        assert!(bench.followed(1));
        bench.says("STARTED");
        bench.pass(120_000);
        // Taken off the desktop: what it saw is kept at once, also when OBS
        // hangs and its thread still waits.
        bench.fake.hung.store(true, Ordering::SeqCst);
        bench.obs.follow(false);
        bench.start();
        assert!(bench.kept(120_000));
        let old = lock(&bench.fake.followers).pop();

        // Out again beside that thread, which has nothing more to say.
        bench.follow();
        assert!(bench.followed(1));
        bench.says("STARTED");
        bench.pass(180_000);
        drop(old);
        assert!(Bench::soon(|| bench
            .obs
            .follower
            .turns
            .load(Ordering::SeqCst)
            == 3));
        assert!(bench.kept(120_000));

        // OBS is forgotten: that stream is kept too, and it waits.
        bench.obs.disconnect();
        let waits = lock(&bench.dock.work).pop();
        bench.start();
        assert!(bench.kept(180_000));
        lock(&bench.fake.followers).clear();
        lock(&bench.dock.work).extend(waits);
        bench.start();
        std::thread::sleep(std::time::Duration::from_millis(60));
        assert!(lock(&bench.fake.followers).is_empty());
        bench.obs.connect(bench.port, PASSWORD.into());
        bench.dock.run();
        bench.start();
        assert!(bench.followed(1));
        Ok(())
    }

    #[test]
    fn obs_is_told_goodbye_and_the_thread_ends() -> std::io::Result<()> {
        let bench = set_up()?;
        let count = |of: &AtomicU32| of.load(Ordering::SeqCst);
        for times in 1..=3 {
            bench.follow();
            assert!(Bench::soon(
                || lock(&bench.fake.followers).len() == times as usize
            ));
            // The stand-in's side stays open until it hears a goodbye.
            assert_eq!(count(&bench.obs.follower.ended), times - 1);
            bench.obs.follow(false);
            assert!(Bench::soon(|| count(&bench.obs.follower.ended) == times));
            assert_eq!(count(&bench.fake.goodbyes), times);
        }
        Ok(())
    }

    #[test]
    fn a_new_password_ends_it_while_nobody_looks() -> std::io::Result<()> {
        let bench = set_up()?;
        *lock(&bench.fake.proof) = Some("other");
        bench.follow();
        assert!(Bench::soon(|| bench.obs.account() == Account::Ended));
        Ok(())
    }
}
