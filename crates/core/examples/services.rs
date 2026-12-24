//! Asks each service that needs no sign-in once, as the app would, and says
//! what the widgets would miss (`.github/workflows/services.yml`, once a day).
//! The app has no telemetry: nobody else tells us when an answer changes.
//!
//! What goes out and how it is read is the app's own (`kaleo_core::online`):
//! nothing here knows a service's address or the form of its answer but
//! through it. Only the sending is curl's, for the app's is Windows'.
//!
//! `services <folder>` keeps the answers in the folder. One line for each
//! service, and exit code 1 when a widget would miss something.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use kaleo_core::online::account::Clock;
use kaleo_core::online::answer::{Answer, Body, Outcome, Request, sort, text};
use kaleo_core::online::history::{Event, Wikipedia};
use kaleo_core::online::met::Met;
use kaleo_core::online::rates::{self, Ecb, Rates};
use kaleo_core::online::{Net, USER_AGENT, github, netlify};
use kaleo_core::weather::{Forecast, Hour, http_or_iso_ms, parse};
use kaleo_core::widgets::WidgetKind as K;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// The city a new weather widget shows.
const NEW_YORK: (f64, f64) = (40.7143, -74.006);
/// The rates as last recorded: every currency in them is one a widget may
/// have picked.
const RECORDED: &str = include_str!("../src/online/fixtures/ecb-90d.xml");

const FORECASTS: &[K] = &[
    K::Weather,
    K::HourlyForecast,
    K::FiveDayForecast,
    K::UvIndex,
    K::Wind,
];
const MONEY: &[K] = &[K::ExchangeRates, K::CurrencyConverter];
const GITHUB: &[K] = &[
    K::GithubStreak,
    K::GithubPulls,
    K::GithubChecks,
    K::GithubStars,
    K::BuildStatus,
];

/// What is missing, and who shows it.
#[derive(Debug, PartialEq)]
struct Miss {
    what: String,
    widgets: &'static [K],
}

/// Notes `what` unless it is all right.
fn need(misses: &mut Vec<Miss>, right: bool, widgets: &'static [K], what: &str) {
    if !right {
        misses.push(Miss {
            what: what.to_owned(),
            widgets,
        });
    }
}

/// "MET Norway: no wind (Wind); no UV index (UV index)".
fn line(service: &str, misses: &[Miss]) -> String {
    let told: Vec<String> = misses
        .iter()
        .map(|miss| {
            let names: Vec<&str> = miss.widgets.iter().map(|kind| kind.name()).collect();
            format!("{} ({})", miss.what, names.join(", "))
        })
        .collect();
    format!("{service}: {}", told.join("; "))
}

/// Why an answer gave no reading. `form` says it for one that came whole.
fn unread(answer: Option<&Answer>, form: impl FnOnce(&str) -> String) -> String {
    let Some(answer) = answer else {
        return "no answer".to_owned();
    };
    let body = answer.body.trim_start();
    let start = body.get(..9).unwrap_or(body).to_ascii_lowercase();
    if answer.status != 200 {
        format!("answered {}", answer.status)
    } else if body.is_empty() {
        "an empty answer".to_owned()
    } else if start.starts_with("<!doctype") || start.starts_with("<html") {
        "a web page in place of data".to_owned()
    } else {
        form(&answer.body)
    }
}

fn met(forecast: Option<&Forecast>, answer: Option<&Answer>, now: i64) -> Vec<Miss> {
    let mut misses = Vec::new();
    let Some(forecast) = forecast else {
        let what = unread(answer, |body| match parse(body) {
            Err(why) => format!("the forecast doesn't read, {why}"),
            Ok(_) => "the forecast doesn't read".to_owned(),
        });
        need(&mut misses, false, FORECASTS, &what);
        return misses;
    };
    let hours: Vec<&Hour> = forecast
        .hours
        .iter()
        .filter(|hour| hour.time_ms + HOUR > now)
        .collect();
    let mut need = |right, widgets, what| need(&mut misses, right, widgets, what);
    need(
        hours.first().is_some_and(|hour| hour.time_ms <= now),
        FORECASTS,
        "no hour for now",
    );
    need(
        hours.len() >= 36,
        &[K::Weather, K::HourlyForecast, K::UvIndex, K::Wind],
        "less than 36 hours ahead",
    );
    need(
        forecast
            .blocks
            .last()
            .is_some_and(|block| block.time_ms > now + 5 * DAY),
        &[K::Weather, K::FiveDayForecast],
        "less than five days ahead",
    );
    need(
        hours
            .iter()
            .map(|hour| hour.temperature)
            .chain(
                forecast
                    .blocks
                    .iter()
                    .flat_map(|block| [block.min, block.max]),
            )
            .all(|warmth| (-60.0..=55.0).contains(&warmth)),
        FORECASTS,
        "a temperature no place on Earth has",
    );
    let day = hours.get(..24).unwrap_or(&hours);
    // No chance of rain is no miss: MET gives one for few places, and the
    // widgets then tell how much falls.
    need(
        day.iter().all(|hour| hour.rain_mm.is_some()),
        &[K::Weather, K::HourlyForecast],
        "no amount of rain",
    );
    need(
        day.iter()
            .all(|hour| hour.feels.is_some() || hour.wind.is_none()),
        &[K::Weather],
        "no humidity",
    );
    need(
        day.iter()
            .all(|hour| hour.wind.is_some_and(|wind| (0.0..=75.0).contains(&wind))),
        &[K::Weather, K::Wind],
        "no wind",
    );
    need(
        day.iter().all(|hour| {
            hour.wind_from
                .is_some_and(|from| (0.0..=360.0).contains(&from))
        }),
        &[K::Wind],
        "no direction of the wind",
    );
    need(
        day.iter()
            .all(|hour| hour.uv.is_some_and(|uv| (0.0..=20.0).contains(&uv))),
        &[K::UvIndex],
        "no UV index",
    );
    // When to ask again, and with what: MET's terms ask for both.
    let dated = |name| {
        answer
            .and_then(|answer| answer.header(name))
            .and_then(http_or_iso_ms)
            .is_some()
    };
    need(
        dated("expires"),
        FORECASTS,
        "no Expires, so no pace to keep",
    );
    need(dated("last-modified"), FORECASTS, "no Last-Modified");
    misses
}

fn ecb(found: Option<&Rates>, answer: Option<&Answer>, now: i64) -> Vec<Miss> {
    let mut misses = Vec::new();
    let Some(found) = found else {
        let what = unread(answer, |_| "no day with rates in the file".to_owned());
        need(&mut misses, false, MONEY, &what);
        return misses;
    };
    let last = found.days.last().map_or("", String::as_str);
    // From Maundy Thursday's afternoon to the Tuesday after Easter's.
    let old = http_or_iso_ms(&format!("{last}T15:00:00Z")).is_none_or(|at| now - at > 6 * DAY);
    need(
        &mut misses,
        !old,
        MONEY,
        &format!("the last rates are of {last}"),
    );
    need(
        &mut misses,
        found.days.len() >= 15,
        &[K::ExchangeRates],
        "less than 15 days, so no month to draw",
    );
    let gone: Vec<String> = rates::read(RECORDED)
        .into_iter()
        .flat_map(|known| known.currencies)
        .map(|known| known.code)
        .filter(|code| !found.currencies.iter().any(|one| one.code == *code))
        .collect();
    need(
        &mut misses,
        gone.is_empty(),
        MONEY,
        &format!("no rate any more for {}", gone.join(", ")),
    );
    let wild: Vec<&str> = found
        .currencies
        .iter()
        .filter(|one| {
            let known: Vec<f64> = one.per_euro.iter().copied().flatten().collect();
            known.windows(2).any(|two| match two {
                [before, after] => !(0.67..=1.5).contains(&(after / before)),
                _ => false,
            })
        })
        .map(|one| one.code.as_str())
        .collect();
    need(
        &mut misses,
        wild.is_empty(),
        MONEY,
        &format!(
            "half as much again from one day to the next for {}",
            wild.join(", ")
        ),
    );
    let dollar = found
        .currencies
        .iter()
        .find(|one| one.code == "USD")
        .and_then(|one| one.per_euro.last().copied().flatten());
    need(
        &mut misses,
        dollar.is_none_or(|rate| (0.5..=2.0).contains(&rate)),
        MONEY,
        "a dollar rate that can't be right",
    );
    misses
}

fn wikipedia(found: Option<&[Event]>, answer: Option<&Answer>, page: &str) -> Vec<Miss> {
    let widgets = &[K::OnThisDay];
    let mut misses = Vec::new();
    let Some(found) = found else {
        let what = unread(answer, |_| "the list doesn't read".to_owned());
        need(&mut misses, false, widgets, &what);
        return misses;
    };
    // The large widget shows four.
    need(
        &mut misses,
        found.len() >= 4,
        widgets,
        &format!("{} events for today", found.len()),
    );
    need(
        &mut misses,
        found
            .iter()
            .all(|event| (-4000..=2200).contains(&event.year)),
        widgets,
        "a year that can't be right",
    );
    need(
        &mut misses,
        found.iter().filter(|event| event.link != page).count() * 2 > found.len(),
        widgets,
        "no article to open for most events",
    );
    misses
}

/// The page a device code is typed on: itself, or GitHub's sign-in first.
fn sign_in(answer: Option<&Answer>, page: &str) -> Vec<Miss> {
    let there = answer.is_some_and(|answer| {
        answer.status == 200
            || answer
                .leads_to(page)
                .is_some_and(|to| to.starts_with(&format!("{}login", github::SITE)))
    });
    let mut misses = Vec::new();
    let what = answer.map_or_else(
        || "no answer".to_owned(),
        |answer| format!("the page to type the code on answered {}", answer.status),
    );
    need(&mut misses, there, GITHUB, &what);
    misses
}

/// Asked without a sign-in, Netlify asks for one: the address is there.
fn asks_for_a_sign_in(answer: Option<&Answer>, now: i64) -> Vec<Miss> {
    let mut misses = Vec::new();
    let what = answer.map_or_else(
        || "no answer".to_owned(),
        |answer| {
            format!(
                "the address of the sites answered {}, not that it wants a sign-in",
                answer.status
            )
        },
    );
    need(
        &mut misses,
        sort(answer, now) == Outcome::SignedOut,
        &[K::NetlifyDeploys],
        &what,
    );
    misses
}

// ---- Asking -----------------------------------------------------------

/// Sends with curl, once, and keeps what came last.
struct Curl {
    folder: Mutex<PathBuf>,
    last: Mutex<Option<Answer>>,
}

/// The status and the headers curl wrote. A proxy's own come before them.
fn head(written: &str) -> Option<(u16, Vec<(String, String)>)> {
    let head = written
        .replace('\r', "")
        .split("\n\n")
        .filter(|part| part.starts_with("HTTP/"))
        .last()?
        .to_owned();
    let mut lines = head.lines();
    let status = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
        .collect();
    Some((status, headers))
}

impl Curl {
    fn ask(&self, request: &Request) -> Option<Answer> {
        // Nothing here has more to say than its address.
        if request.body != Body::None {
            return None;
        }
        let folder = self
            .folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let host = request.url.split('/').nth(2)?;
        let (heads, body) = (
            folder.join(format!("{host}.headers.txt")),
            folder.join(format!("{host}.body.txt")),
        );
        let mut curl = Command::new("curl");
        curl.args(["--silent", "--show-error", "--compressed"])
            .args(["--proto", "=https", "--max-time", "30"])
            .args(["--max-filesize", "4194304"])
            .arg("--dump-header")
            .arg(&heads)
            .arg("--output")
            .arg(&body);
        for (name, value) in &request.headers {
            curl.arg("--header").arg(format!("{name}: {value}"));
        }
        if !curl.arg(&request.url).status().ok()?.success() {
            return None;
        }
        let (status, headers) = head(&std::fs::read_to_string(heads).ok()?)?;
        Some(Answer {
            status,
            headers,
            // No file at all is an answer without a body.
            body: text(std::fs::read(body).unwrap_or_default()),
        })
    }

    fn last(&self) -> Option<Answer> {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn get(&self, url: String) -> Option<Answer> {
        self.send(&Request {
            url,
            headers: vec![("User-Agent", USER_AGENT.to_owned())],
            body: Body::None,
        })
    }
}

impl Net for Curl {
    fn send(&self, request: &Request) -> Option<Answer> {
        let answer = self.ask(request);
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(&answer);
        answer
    }
}

struct Now;

impl Clock for Now {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
    }

    /// Nothing here waits: each service is asked once.
    fn sleep_ms(&self, _: i64) {}
}

static NET: Curl = Curl {
    folder: Mutex::new(PathBuf::new()),
    last: Mutex::new(None),
};

/// The month and the day of `now`, in UTC.
fn date(now: i64) -> Option<(u32, u32)> {
    let year = 1970 + now / (365 * DAY);
    (year - 1..=year)
        .rev()
        .flat_map(|year| (1..=12).rev().map(move |month| (year, month)))
        .flat_map(|(year, month)| (1..=31).rev().map(move |day| (year, month, day)))
        .find(|(year, month, day)| {
            http_or_iso_ms(&format!("{year}-{month:02}-{day:02}T00:00:00Z"))
                .is_some_and(|at| at <= now)
        })
        .map(|(_, month, day)| (month, day))
}

fn all() -> Vec<(&'static str, Vec<Miss>)> {
    let now = Now.now_ms();
    let forecast = Met::new(&NET, &Now, USER_AGENT).forecast(NEW_YORK.0, NEW_YORK.1);
    let met = met(forecast.value.as_deref(), NET.last().as_ref(), now);
    let rates = Ecb::new(&NET, &Now, USER_AGENT).rates();
    let ecb = ecb(rates.value.as_ref(), NET.last().as_ref(), now);
    let (month, day) = date(now).unwrap_or((1, 1));
    let events = Wikipedia::new(&NET, &Now, USER_AGENT).on(month, day, now);
    let events = events.and_then(|read| read.value).map(|list| list.events);
    // The day's own page is what an event without an article links to.
    let page = |link: &str| link.ends_with(&format!("_{day}"));
    let own = events
        .iter()
        .flatten()
        .find(|event| page(&event.link))
        .map_or(String::new(), |event| event.link.clone());
    let wikipedia = wikipedia(events.as_deref(), NET.last().as_ref(), &own);
    let typed = format!("{}login/device", github::SITE);
    let github = sign_in(NET.get(typed.clone()).as_ref(), &typed);
    let sites = NET.get(format!("{}{}", netlify::API, netlify::SITES));
    vec![
        ("MET Norway", met),
        ("The European Central Bank", ecb),
        ("Wikipedia", wikipedia),
        ("GitHub", github),
        ("Netlify", asks_for_a_sign_in(sites.as_ref(), now)),
    ]
}

fn main() -> ExitCode {
    let folder = std::env::args().nth(1).unwrap_or_default();
    if folder.is_empty() || std::fs::create_dir_all(Path::new(&folder)).is_err() {
        eprintln!("services <a folder for the answers>");
        return ExitCode::from(2);
    }
    *NET.folder.lock().unwrap_or_else(PoisonError::into_inner) = folder.into();
    let mark = if std::env::var_os("GITHUB_ACTIONS").is_some() {
        "::error title=A service changed::"
    } else {
        ""
    };
    let mut code = ExitCode::SUCCESS;
    for (service, misses) in all() {
        if misses.is_empty() {
            println!("{service}: all there");
        } else {
            println!("{mark}{}", line(service, &misses));
            code = ExitCode::FAILURE;
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 24 December 2026, 06:20 UTC.
    const NOW: i64 = 1_798_093_200_000;

    fn answer(status: u16, body: &str) -> Answer {
        Answer {
            status,
            headers: vec![
                ("Expires".into(), "Thu, 24 Dec 2026 06:52:00 GMT".into()),
                (
                    "Last-Modified".into(),
                    "Thu, 24 Dec 2026 06:19:00 GMT".into(),
                ),
            ],
            body: body.into(),
        }
    }

    /// 60 hours from `NOW`'s, and then a block every six hours.
    fn forecast(hour: &str) -> String {
        let time = |hours: i64| {
            let (day, hour) = (24 + (6 + hours) / 24, (6 + hours) % 24);
            // December has 31 days.
            let (month, year, day) = if day > 31 {
                (1, 2027, day - 31)
            } else {
                (12, 2026, day)
            };
            format!("{year}-{month:02}-{day:02}T{hour:02}:00:00Z")
        };
        let hours = (0..60).map(|at| {
            format!(
                r#"{{"time":"{}","data":{{"instant":{{"details":{{{hour}}}}},"next_1_hours":{{"summary":{{"symbol_code":"cloudy"}},"details":{{"precipitation_amount":0.0}}}}}}}}"#,
                time(at)
            )
        });
        let blocks = (10..36).map(|at| {
            format!(
                r#"{{"time":"{}","data":{{"instant":{{"details":{{"air_temperature":1.0}}}},"next_6_hours":{{"summary":{{"symbol_code":"rain"}},"details":{{"air_temperature_min":0.5,"air_temperature_max":2.0}}}}}}}}"#,
                time(at * 6)
            )
        });
        let steps: Vec<String> = hours.chain(blocks).collect();
        format!(r#"{{"properties":{{"timeseries":[{}]}}}}"#, steps.join(","))
    }

    const WHOLE: &str = r#""air_temperature":4.2,"relative_humidity":81.0,"wind_speed":3.0,"wind_from_direction":310.0,"ultraviolet_index_clear_sky":0.0"#;

    fn told(service: &str, misses: &[Miss]) -> String {
        if misses.is_empty() {
            String::new()
        } else {
            line(service, misses)
        }
    }

    fn weather(body: &str, now: i64) -> String {
        let answer = answer(200, body);
        told(
            "MET Norway",
            &met(parse(body).ok().as_ref(), Some(&answer), now),
        )
    }

    #[test]
    fn a_whole_forecast_is_no_news() {
        assert_eq!(weather(&forecast(WHOLE), NOW), "");
    }

    #[test]
    fn a_forecast_without_a_part_names_it_and_who_shows_it() {
        assert_eq!(
            weather(&forecast(&WHOLE.replace("wind_speed", "wind_mean")), NOW),
            "MET Norway: no wind (Weather, Wind)"
        );
        assert_eq!(
            weather(&forecast(&WHOLE.replace("index_clear", "clear")), NOW),
            "MET Norway: no UV index (UV index)"
        );
        // Fahrenheit in the summer, or Kelvin.
        assert!(
            weather(&forecast(&WHOLE.replace("4.2", "277.3")), NOW)
                .contains("no hour with a temperature and a sky")
        );
        assert!(
            weather(&forecast(&WHOLE.replace("4.2", "57.2")), NOW)
                .contains("a temperature no place on Earth has")
        );
        assert_eq!(
            weather(&forecast(&WHOLE.replace("humidity", "moisture")), NOW),
            "MET Norway: no humidity (Weather)"
        );
        assert!(weather(&forecast(WHOLE), NOW + 3 * DAY).contains("no hour for now"));
        assert!(
            weather(r#"{"properties":{"series":[]}}"#, NOW).contains("missing field `timeseries`"),
        );
        assert!(
            weather(r#"{"properties":{"timeseries":[]}}"#, NOW)
                .contains("no hour with a temperature and a sky")
        );
    }

    #[test]
    fn no_reading_says_what_came_in_its_place() {
        let line = |answer: Option<Answer>| told("MET Norway", &met(None, answer.as_ref(), NOW));
        let all = " (Weather, Hourly forecast, 5-day forecast, UV index, Wind)";
        for (got, what) in [
            (None, "no answer"),
            (Some(answer(503, "")), "answered 503"),
            (Some(answer(301, "")), "answered 301"),
            (Some(answer(200, " \n")), "an empty answer"),
            (
                Some(answer(200, "\n<!DOCTYPE html><html>")),
                "a web page in place of data",
            ),
        ] {
            assert_eq!(line(got), format!("MET Norway: {what}{all}"));
        }
    }

    #[test]
    fn rates_that_stand_still_or_lose_a_currency_are_told() {
        let money = |body: &str, now| {
            let answer = answer(200, body);
            told(
                "The ECB",
                &ecb(rates::read(body).as_ref(), Some(&answer), now),
            )
        };
        let who = " (Exchange rates, Currency converter)";
        assert_eq!(money(RECORDED, NOW), "", "the last are of the 18th");
        assert_eq!(
            money(RECORDED, NOW + 3 * DAY),
            format!("The ECB: the last rates are of 2026-12-18{who}")
        );
        assert_eq!(
            money(
                &RECORDED.replacen("currency='TRY'", "currency='TRX'", 1),
                NOW
            ),
            format!("The ECB: no rate any more for TRY{who}")
        );
        assert_eq!(
            money(&RECORDED.replacen("rate='177.31'", "rate='1.7731'", 1), NOW),
            format!("The ECB: half as much again from one day to the next for JPY{who}")
        );
        assert!(money(&RECORDED.replace("rate='", "value='"), NOW).contains("no day with rates"));
    }

    #[test]
    fn events_without_years_or_articles_are_told() {
        let page = "https://en.wikipedia.org/wiki/December_24";
        let event = |link: &str| Event {
            year: 1968,
            text: "Apollo 8 went round the Moon.".into(),
            link: link.into(),
        };
        let line = |events: &[Event]| told("Wikipedia", &wikipedia(Some(events), None, page));
        let good = event("https://en.wikipedia.org/wiki/Apollo_8");
        assert_eq!(line(&vec![good.clone(); 5]), "");
        assert_eq!(
            line(&vec![good; 3]),
            "Wikipedia: 3 events for today (On this day)"
        );
        assert!(line(&vec![event(page); 5]).contains("no article to open"));
    }

    #[test]
    fn a_sign_in_is_there_when_its_page_or_the_door_is() {
        let page = "https://github.com/login/device";
        let to = |status: u16, place: &str| Answer {
            status,
            headers: vec![("location".into(), place.into())],
            body: String::new(),
        };
        for there in [
            to(200, ""),
            to(302, "https://github.com/login?return_to=device"),
            to(302, "/login?return_to=device"),
        ] {
            assert_eq!(sign_in(Some(&there), page), []);
        }
        assert_eq!(
            line("GitHub", &sign_in(Some(&to(404, "")), page)),
            "GitHub: the page to type the code on answered 404 (GitHub streak, GitHub PRs, GitHub CI, GitHub stars, Build status)"
        );
        assert_eq!(
            sign_in(Some(&to(302, "https://github.com/features")), page).len(),
            1
        );
        assert_eq!(asks_for_a_sign_in(Some(&answer(401, "{}")), NOW), []);
        assert_eq!(
            line(
                "Netlify",
                &asks_for_a_sign_in(Some(&answer(404, "{}")), NOW)
            ),
            "Netlify: the address of the sites answered 404, not that it wants a sign-in (Netlify deploys)"
        );
    }

    #[test]
    fn reads_the_last_of_curls_headers() {
        let written = "HTTP/1.1 200 Connection established\r\n\r\nHTTP/2 304\r\ndate: Thu, 24 Dec 2026 06:20:00 GMT\r\nexpires: x: y\r\n\r\n";
        assert_eq!(
            head(written),
            Some((
                304,
                vec![
                    ("date".into(), "Thu, 24 Dec 2026 06:20:00 GMT".into()),
                    ("expires".into(), "x: y".into()),
                ]
            ))
        );
        assert_eq!(head(""), None);
    }

    #[test]
    fn knows_the_day() {
        let day = |when: &str| http_or_iso_ms(when).and_then(date);
        assert_eq!(day("2026-12-24T06:20:00Z"), Some((12, 24)));
        assert_eq!(day("2027-01-01T00:00:00Z"), Some((1, 1)));
        assert_eq!(day("2027-03-01T23:59:59Z"), Some((3, 1)));
        assert_eq!(day("2028-02-29T12:00:00Z"), Some((2, 29)));
        assert_eq!(day("2028-12-31T12:00:00Z"), Some((12, 31)));
    }
}
