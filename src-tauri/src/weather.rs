//! Weather (Figma 62:897): MET Norway's forecast for the cities the
//! Weather widgets show. Asked only while a Weather widget is on, through
//! Windows' own HTTP stack, as MET's terms ask: an app User-Agent, no more
//! than 4 decimals of position, and no new request before the last answer's
//! `Expires` (or 10 minutes), sent with `If-Modified-Since`.

use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use kaleo_core::weather::{Forecast, http_or_iso_ms, parse};
use kaleo_core::win::http;
use tracing::{info, warn};

use crate::ipc::{WeatherBlock, WeatherHour, WeatherView};

const USER_AGENT: &str = concat!(
    "KaleoDock/",
    env!("CARGO_PKG_VERSION"),
    " (+https://kaleodock.com; support@kaleodock.com)"
);
/// No new request sooner than this, whatever `Expires` says.
const LEAST_MS: i64 = 10 * 60_000;
/// After a failed request, wait this long before the next.
const RETRY_MS: i64 = 2 * 60_000;
/// How long a read waits for MET before it answers with what it has.
const WAIT: Duration = Duration::from_secs(12);
/// Forecasts kept, one per place.
const PLACES: usize = 8;

struct Entry {
    forecast: Option<Forecast>,
    /// When it was last read from MET, ms since 1970.
    updated_ms: i64,
    /// No request before this.
    next_ms: i64,
    last_modified: Option<String>,
    /// A request is out.
    asking: bool,
    used_ms: i64,
}

static CACHE: OnceLock<Mutex<HashMap<String, Entry>>> = OnceLock::new();

fn cache() -> std::sync::MutexGuard<'static, HashMap<String, Entry>> {
    CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

/// MET's position rule: at most 4 decimals.
fn key(latitude: f64, longitude: f64) -> String {
    format!("{latitude:.4},{longitude:.4}")
}

/// The forecast for a place: from the cache while it is fresh, otherwise
/// asked of MET. When MET can't be reached the last forecast is kept.
pub fn read(latitude: f64, longitude: f64) -> Option<WeatherView> {
    let key = key(latitude, longitude);
    let now = now_ms();
    let since = {
        let mut cache = cache();
        let entry = cache.entry(key.clone()).or_insert(Entry {
            forecast: None,
            updated_ms: 0,
            next_ms: 0,
            last_modified: None,
            asking: false,
            used_ms: now,
        });
        entry.used_ms = now;
        if entry.asking || now < entry.next_ms {
            return view(entry);
        }
        entry.asking = true;
        entry.last_modified.clone()
    };
    let (tx, rx) = mpsc::channel();
    let url = format!(
        "https://api.met.no/weatherapi/locationforecast/2.0/complete?lat={latitude:.4}&lon={longitude:.4}"
    );
    let asked = key.clone();
    let spawned = std::thread::Builder::new()
        .name("weather".into())
        .spawn(move || {
            let answer = http::get(&url, USER_AGENT, since.as_deref());
            store(&asked, answer);
            let _ = tx.send(());
        });
    if let Err(err) = spawned {
        warn!(%err, "weather: no thread");
        if let Some(entry) = cache().get_mut(&key) {
            entry.asking = false;
        }
    } else {
        let _ = rx.recv_timeout(WAIT);
    }
    let mut cache = cache();
    forget_old(&mut cache);
    cache.get(&key).and_then(view)
}

fn store(key: &str, answer: Result<http::Response, http::Error>) {
    let now = now_ms();
    let mut cache = cache();
    let Some(entry) = cache.get_mut(key) else {
        return;
    };
    entry.asking = false;
    match answer {
        Ok(response) if response.status == 200 || response.status == 203 => {
            match parse(&response.body) {
                Ok(forecast) => {
                    info!(
                        hours = forecast.hours.len(),
                        blocks = forecast.blocks.len(),
                        "weather: read"
                    );
                    entry.forecast = Some(forecast);
                    entry.updated_ms = now;
                    entry.last_modified = response.last_modified;
                    entry.next_ms = next(now, response.expires.as_deref());
                }
                Err(err) => {
                    warn!(%err, "weather: MET's answer didn't read");
                    entry.next_ms = now + RETRY_MS;
                }
            }
        }
        Ok(response) if response.status == 304 => {
            entry.updated_ms = now;
            entry.next_ms = next(now, response.expires.as_deref());
        }
        Ok(response) => {
            warn!(status = response.status, "weather: MET said no");
            entry.next_ms = now
                + if response.status == 429 {
                    6 * RETRY_MS
                } else {
                    RETRY_MS
                };
        }
        Err(err) => {
            warn!(%err, "weather: MET not reached");
            entry.next_ms = now + RETRY_MS;
        }
    }
}

fn next(now: i64, expires: Option<&str>) -> i64 {
    expires
        .and_then(http_or_iso_ms)
        .unwrap_or(0)
        .max(now + LEAST_MS)
}

/// Keeps the places in use.
fn forget_old(cache: &mut HashMap<String, Entry>) {
    while cache.len() > PLACES {
        let Some(oldest) = cache
            .iter()
            .filter(|(_, entry)| !entry.asking)
            .min_by_key(|(_, entry)| entry.used_ms)
            .map(|(key, _)| key.clone())
        else {
            return;
        };
        cache.remove(&oldest);
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "times well inside f64's whole numbers"
)]
fn view(entry: &Entry) -> Option<WeatherView> {
    let forecast = entry.forecast.as_ref()?;
    let fahrenheit = kaleo_core::win::desktop_layer::fahrenheit();
    Some(WeatherView {
        fahrenheit,
        mph: fahrenheit || kaleo_core::win::clock::format().locale.ends_with("-GB"),
        updated_ms: entry.updated_ms as f64,
        hours: forecast
            .hours
            .iter()
            .map(|hour| WeatherHour {
                time_ms: hour.time_ms as f64,
                temperature: hour.temperature,
                feels: hour.feels,
                symbol: hour.symbol.clone(),
                rain_mm: hour.rain_mm,
                chance: hour.chance,
                wind: hour.wind,
                gust: hour.gust,
                wind_from: hour.wind_from,
                uv: hour.uv,
            })
            .collect(),
        blocks: forecast
            .blocks
            .iter()
            .map(|block| WeatherBlock {
                time_ms: block.time_ms as f64,
                min: block.min,
                max: block.max,
                symbol: block.symbol.clone(),
                chance: block.chance,
            })
            .collect(),
    })
}
