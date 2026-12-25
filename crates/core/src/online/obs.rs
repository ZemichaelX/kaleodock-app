//! OBS Studio's own WebSocket server (obs-websocket 5, built into OBS since
//! version 28), on this PC only: every connection goes to 127.0.0.1. The
//! password is hashed as the protocol asks and never sent.
//! <https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md>
//!
//! The stream's own settings (`GetStreamServiceSettings`) are never asked
//! for: that answer holds the stream key.

use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{Message, WebSocket};

use crate::outside;

/// The port OBS suggests.
pub const PORT: u16 = 4455;

/// OBS answers from its own memory, on this PC: longer than this is a hang.
const PATIENCE: Duration = Duration::from_secs(3);
/// No answer here is longer than a few KB.
const LONGEST: usize = 256 * 1024;
/// obs-websocket's close code for a wrong password.
const WRONG_PASSWORD: u16 = 4009;

/// Why OBS didn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// OBS isn't running, or its WebSocket server is off.
    NotReached,
    Password,
}

/// obs-websocket's `EventSubscription::Outputs`.
const OUTPUTS: u32 = 1 << 6;

/// What OBS tells of its stream by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Started,
    Stopped,
}

/// A request to OBS: its type and its data.
pub type Ask = (&'static str, Value);

/// An open, signed-in connection.
pub struct Link {
    socket: WebSocket<TcpStream>,
    asked: u32,
}

impl Link {
    /// Connects and signs in. An empty password is for a server that asks
    /// for none.
    ///
    /// It hears no events: the widgets ask when they are seen.
    pub fn open(port: u16, password: &str) -> Result<Self, Trouble> {
        Self::open_for(port, password, 0)
    }

    /// The same, to hear when a stream starts and stops ([`Self::next_turn`]).
    pub fn follow(port: u16, password: &str) -> Result<Self, Trouble> {
        Self::open_for(port, password, OUTPUTS)
    }

    /// The same, to hear the events of an `eventSubscriptions` mask
    /// ([`Self::next_event`]).
    pub(super) fn open_for(port: u16, password: &str, events: u32) -> Result<Self, Trouble> {
        let to = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream = TcpStream::connect_timeout(&to, PATIENCE).map_err(|_| Trouble::NotReached)?;
        stream
            .set_read_timeout(Some(PATIENCE))
            .and_then(|()| stream.set_write_timeout(Some(PATIENCE)))
            .and_then(|()| stream.set_nodelay(true))
            .map_err(|_| Trouble::NotReached)?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(LONGEST))
            .max_frame_size(Some(LONGEST));
        let url = format!("ws://127.0.0.1:{port}/");
        let (socket, _) = tungstenite::client::client_with_config(url, stream, Some(config))
            .map_err(|_| Trouble::NotReached)?;
        let mut link = Self { socket, asked: 0 };
        let hello = link.next(0)?;
        let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": events });
        if let (Some(salt), Some(challenge)) = (
            hello["authentication"]["salt"].as_str(),
            hello["authentication"]["challenge"].as_str(),
        ) {
            identify["authentication"] = answer(password, salt, challenge).into();
        }
        link.send(&json!({ "op": 1, "d": identify }))?;
        link.next(2)?;
        Ok(link)
    }

    /// Asks several things at once. An answer is `None` where OBS said no.
    pub fn ask(&mut self, asks: &[Ask]) -> Result<Vec<Option<Value>>, Trouble> {
        self.asked = self.asked.wrapping_add(1);
        let id = self.asked.to_string();
        let requests: Vec<Value> = asks
            .iter()
            .map(|(kind, data)| json!({ "requestType": kind, "requestData": data }))
            .collect();
        self.send(&json!({ "op": 8, "d": { "requestId": id, "requests": requests } }))?;
        loop {
            let mut answer = self.next(9)?;
            if answer["requestId"] != id.as_str() {
                continue;
            }
            let Value::Array(results) = answer["results"].take() else {
                return Err(Trouble::NotReached);
            };
            let mut answers: Vec<Option<Value>> = results
                .into_iter()
                .map(|mut result| {
                    (result["requestStatus"]["result"] == true)
                        .then(|| result["responseData"].take())
                })
                .collect();
            answers.resize(asks.len(), None);
            return Ok(answers);
        }
    }

    /// How long the stream that is going has been, if one is.
    pub fn streaming_for(&mut self) -> Option<i64> {
        let answers = self.ask(&[("GetStreamStatus", Value::Null)]).ok()?;
        let status = answers.first()?.as_ref()?;
        Some(output(status)?.duration_ms)
    }

    /// Sleeps until a stream starts or stops, however long that takes.
    pub fn next_turn(&mut self) -> Result<Turn, Trouble> {
        self.socket
            .get_ref()
            .set_read_timeout(None)
            .map_err(|_| Trouble::NotReached)?;
        loop {
            let event = self.next(5)?;
            if event["eventType"] != "StreamStateChanged" {
                continue;
            }
            // A lost network (`..._RECONNECTING`) doesn't end the stream.
            match event["eventData"]["outputState"].as_str() {
                Some("OBS_WEBSOCKET_OUTPUT_STARTED") => return Ok(Turn::Started),
                Some("OBS_WEBSOCKET_OUTPUT_STOPPED") => return Ok(Turn::Stopped),
                _ => {}
            }
        }
    }

    /// The next event: its type and its data. Three seconds without one is
    /// [`Trouble::NotReached`], so it is for a link whose events keep
    /// coming. Events that arrive while [`Self::ask`] waits for its answer
    /// are passed over.
    pub fn next_event(&mut self) -> Result<(String, Value), Trouble> {
        let mut event = self.next(5)?;
        let kind = event["eventType"].as_str().unwrap_or_default().to_owned();
        Ok((kind, event["eventData"].take()))
    }

    /// To end [`Self::next_turn`] from another thread.
    pub fn line(&self) -> Option<Line> {
        self.socket.get_ref().try_clone().ok().map(Line)
    }

    /// Says goodbye, so OBS doesn't log a lost client.
    pub fn close(mut self) {
        let _ = self.socket.close(None);
        let _ = self.socket.flush();
    }

    fn send(&mut self, message: &Value) -> Result<(), Trouble> {
        self.socket
            .send(Message::text(message.to_string()))
            .map_err(|_| Trouble::NotReached)
    }

    /// The data of the next message of a kind; others are passed over.
    fn next(&mut self, op: u8) -> Result<Value, Trouble> {
        loop {
            match self.socket.read().map_err(|_| Trouble::NotReached)? {
                Message::Text(text) => {
                    let mut message: Value =
                        serde_json::from_str(&text).map_err(|_| Trouble::NotReached)?;
                    if message["op"] == op {
                        return Ok(message["d"].take());
                    }
                }
                Message::Close(why) => {
                    let wrong = why.is_some_and(|why| u16::from(why.code) == WRONG_PASSWORD);
                    return Err(if wrong {
                        Trouble::Password
                    } else {
                        Trouble::NotReached
                    });
                }
                _ => {}
            }
        }
    }
}

/// The other end of a [`Link`] that another thread listens on.
pub struct Line(TcpStream);

impl Line {
    /// Says goodbye the protocol's way: OBS answers by closing, which wakes
    /// the thread that listens. (Closing only this side doesn't, on
    /// Windows.) A few bytes to this PC, so it doesn't wait.
    pub fn hang_up(self) {
        let mut socket = WebSocket::from_raw_socket(self.0, Role::Client, None);
        if socket.close(None).and_then(|()| socket.flush()).is_err() {
            let _ = socket.get_ref().shutdown(Shutdown::Both);
        }
    }
}

/// What proves the password without sending it.
fn answer(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |text: String| STANDARD.encode(Sha256::digest(text));
    let secret = hash(format!("{password}{salt}"));
    hash(format!("{secret}{challenge}"))
}

/// The answers of one look at OBS.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    pub stream: Option<Output>,
    pub recording: Option<Output>,
    /// Frames OBS was too slow to encode, and to draw, since it started.
    pub encoder_lag: u32,
    pub render_lag: u32,
    pub fps: u32,
    /// Free where recordings go.
    pub free_bytes: Option<u64>,
    /// The scene that is on.
    pub scene: Option<String>,
}

/// A stream or a recording that is going.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Output {
    pub duration_ms: i64,
    pub bytes: u64,
    pub skipped: u32,
    pub frames: u32,
    pub reconnecting: bool,
    pub paused: bool,
}

/// What a look asks.
#[must_use]
pub fn look_asks() -> [Ask; 4] {
    [
        ("GetStreamStatus", Value::Null),
        ("GetRecordStatus", Value::Null),
        ("GetStats", Value::Null),
        ("GetCurrentProgramScene", Value::Null),
    ]
}

/// Reads a look; `None` while OBS is still starting.
#[must_use]
pub fn read_look(answers: &[Option<Value>]) -> Option<Look> {
    let [stream, recording, stats, scene] = answers else {
        return None;
    };
    let (stream, recording, stats) = (stream.as_ref()?, recording.as_ref()?, stats.as_ref()?);
    Some(Look {
        stream: output(stream),
        recording: output(recording),
        encoder_lag: small(&stats["outputSkippedFrames"]),
        render_lag: small(&stats["renderSkippedFrames"]),
        fps: small(&stats["activeFps"]),
        free_bytes: stats["availableDiskSpace"]
            .as_f64()
            .map(|mb| whole(mb * 1024.0 * 1024.0)),
        scene: scene
            .as_ref()
            .and_then(|scene| {
                scene["sceneName"]
                    .as_str()
                    .or(scene["currentProgramSceneName"].as_str())
            })
            .map(|name| outside::words(name.to_owned())),
    })
}

fn output(status: &Value) -> Option<Output> {
    let count = |name: &str| status[name].as_f64().map_or(0, whole);
    (status["outputActive"] == true).then(|| Output {
        duration_ms: i64::try_from(count("outputDuration")).unwrap_or(0),
        bytes: count("outputBytes"),
        skipped: small(&status["outputSkippedFrames"]),
        frames: small(&status["outputTotalFrames"]),
        reconnecting: status["outputReconnecting"] == true,
        paused: status["outputPaused"] == true,
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to what fits first"
)]
fn whole(value: f64) -> u64 {
    value.clamp(0.0, 9e15).round() as u64
}

fn small(value: &Value) -> u32 {
    value
        .as_f64()
        .map_or(0, |value| u32::try_from(whole(value)).unwrap_or(u32::MAX))
}

/// How OBS is set up; it can't change while an output is going.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Setup {
    /// "1080p 60".
    pub video: Option<String>,
    /// In simple mode only: advanced mode keeps it in the encoder's own file.
    pub target_kbps: Option<u32>,
    /// "NVENC".
    pub encoder: Option<String>,
    /// "MKV".
    pub format: Option<String>,
    /// The letter of the disk recordings go to. Not the folder: its path
    /// can hold the user's name.
    pub disk: Option<char>,
}

/// What a look at the setup asks.
#[must_use]
pub fn setup_asks() -> [Ask; 8] {
    let profile = |category: &str, name: &str| {
        (
            "GetProfileParameter",
            json!({ "parameterCategory": category, "parameterName": name }),
        )
    };
    [
        ("GetVideoSettings", Value::Null),
        ("GetRecordDirectory", Value::Null),
        profile("Output", "Mode"),
        profile("SimpleOutput", "VBitrate"),
        profile("SimpleOutput", "StreamEncoder"),
        profile("SimpleOutput", "RecFormat2"),
        profile("AdvOut", "Encoder"),
        profile("AdvOut", "RecFormat2"),
    ]
}

#[must_use]
pub fn read_setup(answers: &[Option<Value>]) -> Setup {
    let at = |index: usize| answers.get(index).and_then(Option::as_ref);
    let text = |index: usize| {
        let answer = at(index)?;
        answer["parameterValue"]
            .as_str()
            .or(answer["defaultParameterValue"].as_str())
    };
    let advanced = text(2).is_some_and(|mode| mode.eq_ignore_ascii_case("advanced"));
    let (encoder, format) = if advanced { (6, 7) } else { (4, 5) };
    Setup {
        video: at(0).and_then(|video| {
            let height = small(&video["outputHeight"]);
            let fps = video["fpsNumerator"].as_f64()? / video["fpsDenominator"].as_f64()?;
            (height > 0 && fps.is_finite()).then(|| format!("{height}p {fps:.0}"))
        }),
        target_kbps: (!advanced)
            .then(|| text(3)?.parse().ok())
            .flatten()
            .filter(|kbps| *kbps > 0),
        encoder: text(encoder).map(encoder_name),
        format: text(format).map(format_name),
        disk: at(1)
            .and_then(|folder| folder["recordDirectory"].as_str())
            .and_then(disk),
    }
}

/// "C" from `C:/Videos`.
fn disk(folder: &str) -> Option<char> {
    let mut letters = folder.chars();
    let letter = letters.next().filter(char::is_ascii_alphabetic)?;
    (letters.next() == Some(':')).then(|| letter.to_ascii_uppercase())
}

/// OBS' name for an encoder, as people know it.
fn encoder_name(id: &str) -> String {
    let id = id.to_ascii_lowercase();
    [
        ("nvenc", "NVENC"),
        ("qsv", "QSV"),
        ("amf", "AMF"),
        ("amd", "AMF"),
        ("x264", "x264"),
        ("aom", "AV1"),
        ("svt", "AV1"),
    ]
    .into_iter()
    .find_map(|(part, name)| id.contains(part).then(|| name.to_owned()))
    .unwrap_or_else(|| "Other".to_owned())
}

/// "MP4" from `hybrid_mp4`.
fn format_name(id: &str) -> String {
    id.rsplit('_').next().unwrap_or(id).to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proves_the_password_as_the_protocol_says() {
        // Worked out from the protocol's steps with Python's hashlib.
        assert_eq!(
            answer(
                "supersecretpassword",
                "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=",
                "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=",
            ),
            "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4="
        );
    }

    fn profile(value: &str) -> Value {
        json!({ "parameterValue": value, "defaultParameterValue": null })
    }

    #[test]
    fn reads_the_setup_in_both_modes() {
        let video =
            || Some(json!({ "outputHeight": 1080, "fpsNumerator": 60000, "fpsDenominator": 1001 }));
        let folder = || Some(json!({ "recordDirectory": "d:/Videos" }));
        let mut answers = vec![
            video(),
            folder(),
            Some(profile("Simple")),
            Some(profile("6000")),
            Some(profile("nvenc")),
            Some(profile("hybrid_mp4")),
            Some(profile("obs_x264")),
            Some(profile("mkv")),
        ];
        assert_eq!(
            read_setup(&answers),
            Setup {
                video: Some("1080p 60".into()),
                target_kbps: Some(6000),
                encoder: Some("NVENC".into()),
                format: Some("MP4".into()),
                disk: Some('D'),
            }
        );
        answers[2] = Some(profile("Advanced"));
        let setup = read_setup(&answers);
        assert_eq!(setup.target_kbps, None);
        assert_eq!(setup.encoder.as_deref(), Some("x264"));
        assert_eq!(setup.format.as_deref(), Some("MKV"));
        assert_eq!(read_setup(&[]), Setup::default());
    }

    #[test]
    fn a_folder_without_a_letter_names_no_disk() {
        assert_eq!(disk("//nas/videos"), None);
        assert_eq!(disk(""), None);
    }

    #[test]
    fn names_encoders_as_people_do() {
        for (id, name) in [
            ("obs_nvenc_h264_tex", "NVENC"),
            ("obs_qsv11_v2", "QSV"),
            ("h264_texture_amf", "AMF"),
            ("ffmpeg_aom_av1", "AV1"),
            ("something_new", "Other"),
        ] {
            assert_eq!(encoder_name(id), name);
        }
    }
}
