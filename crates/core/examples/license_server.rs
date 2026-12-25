//! A stand-in for the site's license API, for the CI license job only
//! (`scripts/ci/license-path.ps1`). It signs with a key made for tests,
//! never the owner's; only the bench build can be told to trust it.
//!
//! - `public-key`: prints the test key's public half, base64url.
//! - `state <machine-guid> <out> [name=value ...]`: writes a plain
//!   `license.json` for this PC. The app reads a plain file once and saves
//!   it protected. Without more it is a paid key 31 days offline: a trial
//!   that started 40 days ago, and a token that ran out a day ago.
//!   `trial=<days ago>`, `token=<seconds it has left>` or `token=none`,
//!   `checked=<seconds ago>`, `uninstalled=yes`, `off=yes` (the site turned
//!   the key off) and `key=none` change that.
//! - `serve <port> <answer-file>`: answers `POST /activate` and
//!   `/validate`, with the site's `Date` in every reply. The answer file is
//!   read on every request. Its first word is the answer: `token` (a fresh
//!   30-day token), `revoked`, `refunded` (`revoked` with the refund for its
//!   reason), `invalid_key`, `not_activated`,
//!   `device_limit`, `unavailable`, or one of three for a PC with no spot,
//!   whose `validate` says `not_activated`: `reactivate` (`activate` gives a
//!   token), `full` (`activate` says `device_limit`) and `support` (support
//!   took this PC off, and `activate` gives a token). A number after it is how many seconds the
//!   site's clock is from this PC's: `token -5184000` is what a PC sees
//!   whose own clock is 60 days ahead. Each request is printed as one line:
//!   its action and the answer, never the key.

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

/// The value of `name=value` in `options`.
fn option<'a>(options: &'a [&str], name: &str) -> Option<&'a str> {
    options
        .iter()
        .filter_map(|option| option.split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

fn number(options: &[&str], name: &str, usual: i64) -> Result<i64, String> {
    option(options, name).map_or(Ok(usual), |value| {
        value.parse().map_err(|_| format!("{name}={value}?"))
    })
}

fn state(guid: &str, out: &str, options: &[&str]) -> Result<(), String> {
    let device = license::device_id(guid);
    let now = now_s();
    let mut json = serde_json::json!({
        "trialStartedMs": (now - number(options, "trial", 40)? * DAY_S) * 1000,
        "highWaterMs": now * 1000,
    });
    if option(options, "key") != Some("none") {
        json["key"] = KEY.into();
        json["checkedMs"] = ((now - number(options, "checked", 31 * DAY_S)?) * 1000).into();
        if option(options, "token") != Some("none") {
            let exp = now + number(options, "token", -DAY_S)?;
            json["token"] = token(&device, exp - 30 * DAY_S, exp).into();
        }
        json["uninstalled"] = (option(options, "uninstalled") == Some("yes")).into();
        if option(options, "off") == Some("yes") {
            json["gone"] = "revoked".into();
            json["offSinceMs"] = json["checkedMs"].clone();
        }
    }
    std::fs::write(out, json.to_string()).map_err(|err| err.to_string())
}

/// `at` (Unix seconds) as an HTTP `Date`.
fn http_date(at: i64) -> String {
    const WEEKDAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (days, second) = (at.div_euclid(DAY_S), at.rem_euclid(DAY_S));
    let named = |names: &[&'static str], at: i64| {
        usize::try_from(at)
            .ok()
            .and_then(|at| names.get(at).copied())
            .unwrap_or_default()
    };
    // Howard Hinnant's `civil_from_days`.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * from_march + 2) / 5 + 1;
    let month = (from_march + 2) % 12;
    let year = year_of_era + era * 400 + i64::from(month < 2);
    format!(
        "{}, {day:02} {} {year:04} {:02}:{:02}:{:02} GMT",
        named(&WEEKDAYS, days.rem_euclid(7)),
        named(&MONTHS, month),
        second / 3600,
        second / 60 % 60,
        second % 60
    )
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

fn reply(mut stream: &TcpStream, now: i64, status: &str, body: &str) {
    let text = format!(
        "HTTP/1.1 {status}\r\nDate: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        http_date(now),
        body.len()
    );
    let _ = stream.write_all(text.as_bytes());
    let _ = stream.flush();
}

fn answer(stream: &TcpStream, answers: &str) {
    let said = std::fs::read_to_string(answers).unwrap_or_default();
    let mut said = said.split_whitespace();
    let word = said.next().unwrap_or_default();
    let now = now_s() + said.next().and_then(|by| by.parse().ok()).unwrap_or(0);
    let Some((path, body)) = read_request(stream) else {
        reply(
            stream,
            now,
            "400 Bad Request",
            r#"{"error":"invalid_request"}"#,
        );
        return;
    };
    let action = path.rsplit('/').next().unwrap_or_default().to_owned();
    let device = body
        .get("deviceId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let word = match (word, action.as_str()) {
        ("reactivate", "activate") => "token",
        ("reactivate" | "full", "validate") => "not_activated",
        ("full", _) => "device_limit",
        ("support", "activate") => "token",
        (word, _) => word,
    };
    // As the site answers: src/lib/server/licenseApi.ts, licenseStore.ts.
    let (status, body) = match word {
        "token" => (
            "200 OK",
            format!(
                r#"{{"ok":true,"token":"{}","devices":{{"used":1,"max":3}}}}"#,
                token(device, now, now + 30 * DAY_S)
            ),
        ),
        "revoked" => ("403 Forbidden", refusal(word)),
        "refunded" => (
            "403 Forbidden",
            r#"{"ok":false,"error":"revoked","reason":"refund"}"#.to_owned(),
        ),
        "invalid_key" => ("404 Not Found", refusal(word)),
        "not_activated" => (
            "404 Not Found",
            r#"{"ok":false,"error":"not_activated","devices":{"used":1,"max":3}}"#.to_owned(),
        ),
        "support" => (
            "404 Not Found",
            r#"{"ok":false,"error":"not_activated","reason":"support","devices":{"used":1,"max":3}}"#
                .to_owned(),
        ),
        "device_limit" => (
            "409 Conflict",
            r#"{"ok":false,"error":"device_limit","devices":{"used":3,"max":3}}"#.to_owned(),
        ),
        _ => ("503 Service Unavailable", refusal("unavailable")),
    };
    reply(stream, now, status, &body);
    println!("{action} {word}");
}

fn refusal(error: &str) -> String {
    format!(r#"{{"ok":false,"error":"{error}"}}"#)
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
        ["state", guid, out, options @ ..] => state(guid, out, options),
        ["serve", port, answers] => serve(port, answers),
        _ => Err(
            "usage: public-key | state <machine-guid> <out> [name=value ...] | serve <port> <answer-file>"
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
