//! A stand-in for the site's license API, for the CI license job only
//! (`scripts/ci/license-path.ps1`). It signs with a key made for tests,
//! never the owner's; only the bench build can be told to trust it.
//!
//! - `public-key`: prints the test key's public half, base64url.
//! - `stale <machine-guid> <out>`: writes a plain `license.json` for this
//!   PC: a key, a token that ran out a day ago (issued 31 days ago), and
//!   a trial that started 40 days ago. The app reads a plain file once
//!   and saves it protected.
//! - `serve <port> <answer-file>`: answers `POST /activate` and
//!   `/validate`. The answer file holds one word, read on every request:
//!   `token` (a fresh 30-day token), `revoked`, `not_activated`,
//!   `reactivate` (`validate` says `not_activated`, `activate` gives a
//!   token) or `unavailable`. Each request is printed as one line: its action and
//!   the answer, never the key.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use kaleo_core::license::{self, Claims};

/// The test signing key. Public on purpose: only a bench build, given
/// its public half at run time, takes tokens signed with it.
const SECRET: [u8; 32] = [0x4b; 32];
const DAY_S: i64 = 86_400;
const KEY: &str = "KD-7Q4M-2XRT-9HCP-MW3B";

fn now_s() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

fn token(device_id: &str, iat: i64, exp: i64) -> String {
    license::sign(
        &Claims {
            v: 1,
            lic: "ci-test".to_owned(),
            dev: license::device_hash(device_id),
            env: "live".to_owned(),
            max: 3,
            iat,
            exp,
        },
        &SECRET,
    )
}

fn public_key() -> String {
    use base64::Engine as _;
    let key = ed25519_dalek::SigningKey::from_bytes(&SECRET).verifying_key();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(key.as_bytes())
}

fn stale(guid: &str, out: &str) -> Result<(), String> {
    let device = license::device_id(guid);
    let now = now_s();
    let json = serde_json::json!({
        "trialStartedMs": (now - 40 * DAY_S) * 1000,
        "key": KEY,
        "token": token(&device, now - 31 * DAY_S, now - DAY_S),
        "checkedMs": (now - 31 * DAY_S) * 1000,
        "highWaterMs": now * 1000,
    });
    std::fs::write(out, json.to_string()).map_err(|err| err.to_string())
}

/// The request's path and JSON body.
fn read_request(stream: &TcpStream) -> Option<(String, serde_json::Value)> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_owned();
    let mut length = 0usize;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some((path, serde_json::from_slice(&body).ok()?))
}

fn reply(mut stream: &TcpStream, status: &str, body: &str) {
    let text = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(text.as_bytes());
    let _ = stream.flush();
}

fn answer(stream: &TcpStream, answers: &str) {
    let Some((path, body)) = read_request(stream) else {
        reply(stream, "400 Bad Request", r#"{"error":"invalid_request"}"#);
        return;
    };
    let action = path.rsplit('/').next().unwrap_or_default().to_owned();
    let device = body
        .get("deviceId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let word = std::fs::read_to_string(answers).unwrap_or_default();
    let word = word.trim();
    let devices = r#""devices":{"used":1,"max":3}"#;
    let word = match (word, action.as_str()) {
        ("reactivate", "activate") => "token",
        ("reactivate", _) => "not_activated",
        (word, _) => word,
    };
    match word {
        "token" => {
            let now = now_s();
            let fresh = token(device, now, now + 30 * DAY_S);
            reply(
                stream,
                "200 OK",
                &format!(r#"{{"token":"{fresh}",{devices}}}"#),
            );
        }
        "revoked" => reply(stream, "403 Forbidden", r#"{"error":"revoked"}"#),
        "not_activated" => reply(stream, "404 Not Found", r#"{"error":"not_activated"}"#),
        _ => reply(
            stream,
            "503 Service Unavailable",
            r#"{"error":"unavailable"}"#,
        ),
    }
    println!("{action} {word}");
}

fn serve(port: &str, answers: &str) -> Result<(), String> {
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).map_err(|err| err.to_string())?;
    println!("listening");
    for stream in listener.incoming().flatten() {
        answer(&stream, answers);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["public-key"] => {
            println!("{}", public_key());
            Ok(())
        }
        ["stale", guid, out] => stale(guid, out),
        ["serve", port, answers] => serve(port, answers),
        _ => Err(
            "usage: public-key | stale <machine-guid> <out> | serve <port> <answer-file>"
                .to_owned(),
        ),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}
