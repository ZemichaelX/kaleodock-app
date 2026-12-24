//! The European Central Bank's reference rates, for Exchange rates and
//! Currency converter: one file with every currency's rate on each working
//! day of the last 90 days, shared by every widget. No account.

use super::answer::{Answer, Body, Outcome, Request, sort, unread};
use super::desk::{Desk, Got, Reading};
use super::{Net, account::Clock};
use crate::weather::http_or_iso_ms;

const URL: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-hist-90d.xml";
const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// The charts go back this far.
const KEPT: i64 = 31 * DAY;

/// New rates come out for every PC at once: they ask for them over this long.
const SPREAD: i64 = 90 * 60_000;
/// The longest the ECB goes without new rates, with a day to spare: from
/// the Thursday before Easter to the Tuesday after it.
const OLD: i64 = 6 * DAY;

/// The rates of the last 31 days.
#[derive(Debug, Clone, PartialEq)]
pub struct Rates {
    /// "2026-12-21", oldest first: the ECB's working days.
    pub days: Vec<String>,
    /// Those with a rate on the last day, in the ECB's order; no euro.
    pub currencies: Vec<Currency>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Currency {
    /// "USD".
    pub code: String,
    /// How many of it a euro buys, for each of `days`; `None` where the
    /// ECB gave none.
    pub per_euro: Vec<Option<f64>>,
}

/// An attribute of a tag, in either kind of quotes.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    tag.split_ascii_whitespace().find_map(|part| {
        let value = part.strip_prefix(name)?.strip_prefix('=')?;
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        value.get(1..)?.split(quote).next()
    })
}

/// The start of a day like "2026-12-21", ms since 1970.
fn day_ms(day: &str) -> Option<i64> {
    http_or_iso_ms(&format!("{day}T00:00:00Z"))
}

/// When a day began, its name, and each currency's rate on it.
type Day<'a> = (i64, &'a str, Vec<(&'a str, f64)>);

/// Reads the ECB's file: `<Cube time="…">` for each day, and in it a
/// `<Cube currency="…" rate="…"/>` for each currency. None of it when the
/// file breaks off: "1.1" may be the start of "1.1574".
#[must_use]
pub fn read(xml: &str) -> Option<Rates> {
    let single = xml
        .split("<Cube")
        .skip(1)
        .filter(|tag| tag.split('>').next().is_some_and(|tag| tag.ends_with('/')))
        .count();
    let opened = xml.matches("<Cube").count() - single;
    if opened != xml.matches("</Cube>").count() {
        return None;
    }
    let mut found: Vec<Day> = Vec::new();
    for tag in xml.split("<Cube").skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        if let Some(day) = attribute(tag, "time") {
            found.push((day_ms(day)?, day, Vec::new()));
        } else if let (Some(code), Some(rate)) =
            (attribute(tag, "currency"), attribute(tag, "rate"))
        {
            // A currency the ECB stopped quoting has "N/A".
            let rate = rate.parse::<f64>().ok();
            if let (Some((.., rates)), Some(rate)) =
                (found.last_mut(), rate.filter(|r| r.is_finite() && *r > 0.0))
            {
                rates.push((code, rate));
            }
        }
    }
    found.retain(|(.., rates)| !rates.is_empty());
    found.sort_by_key(|(at, ..)| *at);
    let (last, _, latest) = found.last()?;
    let from = last - KEPT;
    let codes: Vec<&str> = latest.iter().map(|(code, _)| *code).collect();
    found.retain(|(at, ..)| *at >= from);
    Some(Rates {
        days: found.iter().map(|(_, day, _)| (*day).to_owned()).collect(),
        currencies: codes
            .into_iter()
            .map(|code| Currency {
                code: code.to_owned(),
                per_euro: found
                    .iter()
                    .map(|(.., rates)| {
                        let rate = rates.iter().find(|(known, _)| *known == code);
                        rate.map(|(_, rate)| *rate)
                    })
                    .collect(),
            })
            .collect(),
    })
}

/// How long ago the last rates were published.
fn age(rates: &Rates, answer: &Answer, now_ms: i64) -> i64 {
    let day = rates.days.last().and_then(|day| day_ms(day));
    day.map_or(0, |day| {
        answer.until(day + 15 * HOUR, now_ms).saturating_neg()
    })
}

/// How long the rates of `day` stay the newest. The ECB publishes around
/// 16:00 in Frankfurt on working days, which is 15:00 UTC at the latest.
/// When new ones are late, every hour for three hours, and then every six:
/// it is a holiday. All of it `later` by this PC's part of [`SPREAD`].
fn wait(day: &str, now_ms: i64, later: i64) -> i64 {
    let Some(day) = day_ms(day) else {
        return 6 * HOUR;
    };
    // 1970 began on a Thursday; 0 is Monday.
    let ahead = match (day / DAY + 3).rem_euclid(7) {
        4 => 3,
        5 => 2,
        _ => 1,
    };
    let due = day + ahead * DAY + 15 * HOUR + HOUR / 4 + later;
    match now_ms - due {
        early if early < 0 => -early,
        late if late < 3 * HOUR => HOUR,
        _ => 6 * HOUR,
    }
}

/// The one reading, and when to ask again.
pub struct Ecb {
    net: &'static dyn Net,
    clock: &'static dyn Clock,
    user_agent: &'static str,
    desk: Desk<(), Rates>,
}

impl Ecb {
    #[must_use]
    pub const fn new(
        net: &'static dyn Net,
        clock: &'static dyn Clock,
        user_agent: &'static str,
    ) -> Self {
        Self {
            net,
            clock,
            user_agent,
            desk: Desk::new(1),
        }
    }

    /// May wait for the network: call it off the UI.
    pub fn rates(&self) -> Reading<Rates> {
        let now = || self.clock.now_ms();
        let later = self.clock.part_of(SPREAD);
        self.desk.read(&(), 6 * HOUR, &now, |_| {
            let answer = self.net.send(&Request {
                url: URL.to_owned(),
                headers: vec![("User-Agent", self.user_agent.to_owned())],
                body: Body::None,
            });
            let outcome = match sort(answer.as_ref(), now()) {
                // There is no signing in here: a 401 is a plain no.
                Outcome::SignedOut => Outcome::Refused,
                outcome => outcome,
            };
            let (Outcome::Fresh, Some(answer)) = (outcome, answer) else {
                return Got::none(outcome);
            };
            let Some(rates) = read(&answer.body) else {
                return Got::none(unread(&answer));
            };
            let every_ms = rates.days.last().map(|day| wait(day, now(), later));
            let age = age(&rates, &answer, now());
            let got = if age > OLD {
                Got::old(rates, now() - age)
            } else {
                Got::fresh(rates)
            };
            Got { every_ms, ..got }
        })
    }

    /// Windows is back on the network: the next question is asked at once.
    pub fn back_online(&self) {
        self.desk.back_online();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicI64, AtomicU16, AtomicU32, Ordering};

    use super::super::answer::Answer;
    use super::super::poll::Health;
    use super::*;

    const FILE: &str = include_str!("fixtures/ecb-90d.xml");

    fn at(when: &str) -> i64 {
        http_or_iso_ms(when).unwrap_or_default()
    }

    #[test]
    fn reads_the_last_month_oldest_first() {
        let rates = read(FILE);
        let Some(rates) = rates else {
            unreachable!("the file reads")
        };
        assert_eq!(
            rates.days.first().map(String::as_str),
            Some("2026-11-17"),
            "31 days back, not the whole file"
        );
        assert_eq!(rates.days.last().map(String::as_str), Some("2026-12-18"));
        let dollar = rates.currencies.first();
        assert_eq!(dollar.map(|one| one.code.as_str()), Some("USD"));
        assert_eq!(
            dollar.and_then(|one| one.per_euro.last().copied().flatten()),
            Some(1.1574)
        );
        for one in &rates.currencies {
            assert_eq!(one.per_euro.len(), rates.days.len(), "{}", one.code);
        }
    }

    #[test]
    fn reads_either_quotes_and_order_and_leaves_gaps_open() {
        let rates = read(
            "<Cube><Cube time='2026-12-18'><Cube rate='1.2' currency='USD'/><Cube currency='CHF' rate='0.9'/><Cube currency='RUB' rate='N/A'/></Cube>
             <Cube time=\"2026-12-17\"><Cube currency=\"USD\" rate=\"1.1\"/><Cube currency=\"RUB\" rate=\"90\"/></Cube></Cube>",
        );
        let currency = |code: &str, per_euro: Vec<Option<f64>>| Currency {
            code: code.into(),
            per_euro,
        };
        assert_eq!(
            rates,
            Some(Rates {
                days: vec!["2026-12-17".into(), "2026-12-18".into()],
                currencies: vec![
                    currency("USD", vec![Some(1.1), Some(1.2)]),
                    currency("CHF", vec![None, Some(0.9)]),
                ],
            })
        );
    }

    #[test]
    fn a_page_that_is_no_rates_file_is_no_reading() {
        for page in [
            "",
            "<html><body>Maintenance</body></html>",
            "<Cube time='soon'><Cube currency='USD' rate='1'/></Cube>",
            "<Cube><Cube time='2026-12-18'></Cube></Cube>",
            // It breaks off within a rate, a tag, or a day.
            "<Cube><Cube time='2026-12-18'><Cube currency='USD' rate='1.1",
            "<Cube><Cube time='2026-12-18'><Cube currency='USD' rate='1.1574'/><Cube curr",
            "<Cube><Cube time='2026-12-18'><Cube currency='USD' rate='1.1574'/></Cube>",
        ] {
            assert_eq!(read(page), None, "{page}");
        }
    }

    #[test]
    fn asks_again_when_new_rates_are_due() {
        // Friday's rates last until Monday's.
        let friday = "2026-12-18";
        assert_eq!(wait(friday, at("2026-12-21T14:15:00Z"), 0), HOUR);
        assert_eq!(wait(friday, at("2026-12-19T15:15:00Z"), 0), 2 * DAY);
        // A Monday's until Tuesday's.
        assert_eq!(wait("2026-12-21", at("2026-12-21T15:15:00Z"), 0), DAY);
        // Late, and then a holiday.
        assert_eq!(wait(friday, at("2026-12-21T15:15:00Z"), 0), HOUR);
        assert_eq!(wait(friday, at("2026-12-21T18:15:00Z"), 0), 6 * HOUR);
        // Not every PC at 15:15: this one half an hour later.
        let half = HOUR / 2;
        assert_eq!(wait(friday, at("2026-12-21T14:15:00Z"), half), HOUR + half);
        assert_eq!(wait(friday, at("2026-12-21T15:15:00Z"), half), half);
        assert_eq!(wait(friday, at("2026-12-21T15:45:00Z"), half), HOUR);
    }

    struct Bank {
        now: AtomicI64,
        /// 0 is no network.
        status: AtomicU16,
        asked: AtomicU32,
        last: Mutex<Option<Request>>,
    }

    static BANK: Bank = Bank {
        now: AtomicI64::new(0),
        status: AtomicU16::new(200),
        asked: AtomicU32::new(0),
        last: Mutex::new(None),
    };

    impl Net for Bank {
        fn send(&self, request: &Request) -> Option<Answer> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut last) = self.last.lock() {
                *last = Some(request.clone());
            }
            let status = self.status.load(Ordering::SeqCst);
            (status != 0).then(|| Answer {
                status,
                headers: Vec::new(),
                body: if status == 200 {
                    FILE.into()
                } else {
                    String::new()
                },
            })
        }
    }

    impl Clock for Bank {
        fn now_ms(&self) -> i64 {
            self.now.load(Ordering::SeqCst)
        }
        fn sleep_ms(&self, _: i64) {}
    }

    #[test]
    fn one_question_a_day_and_the_last_rates_stay_through_trouble() {
        let ecb = Ecb::new(&BANK, &BANK, "KaleoDock/test");
        let asked = || BANK.asked.load(Ordering::SeqCst);
        let meanwhile = |when: &str, status: u16| {
            BANK.now.store(at(when), Ordering::SeqCst);
            BANK.status.store(status, Ordering::SeqCst);
        };
        meanwhile("2026-12-18T20:00:00Z", 200);
        let first = ecb.rates();
        assert_eq!(first.health, Health::Good);
        assert_eq!(first.next_ms, at("2026-12-21T15:15:00Z"));
        meanwhile("2026-12-21T15:00:00Z", 200);
        assert_eq!(ecb.rates(), first);
        assert_eq!(asked(), 1);
        for (status, health) in [
            (0, Health::Offline),
            (429, Health::Limited),
            (401, Health::Refused),
            (503, Health::Refused),
        ] {
            meanwhile("2026-12-21T15:15:00Z", status);
            BANK.now
                .fetch_add(i64::from(asked()) * 2 * HOUR, Ordering::SeqCst);
            let read = ecb.rates();
            assert_eq!((read.health, read.value), (health, first.value.clone()));
        }
        assert_eq!(asked(), 5);
        // What goes out: the file's address and the app's name.
        let sent = BANK.last.lock().ok().and_then(|last| last.clone());
        assert_eq!(
            sent,
            Some(Request {
                url: URL.into(),
                headers: vec![("User-Agent", "KaleoDock/test".into())],
                body: Body::None,
            })
        );
    }

    /// The recorded file, broken in one way, with the date of the answer.
    struct Broken(&'static str, &'static str, &'static str);

    impl Net for Broken {
        fn send(&self, _: &Request) -> Option<Answer> {
            Some(Answer {
                status: 200,
                headers: vec![("Date".into(), self.2.into())],
                body: FILE.replace(self.0, self.1),
            })
        }
    }

    impl Clock for Broken {
        fn now_ms(&self) -> i64 {
            at("2026-12-24T12:00:00Z")
        }
        fn sleep_ms(&self, _: i64) {}
    }

    #[test]
    fn broken_copies_give_no_rates_and_old_ones_their_age() {
        const TODAY: &str = "Thu, 24 Dec 2026 12:00:00 GMT";
        static DECIMALS: Broken = Broken("rate='", "rate='EUR ", TODAY);
        static NAMES: Broken = Broken("currency=", "code=", TODAY);
        static CUT: Broken = Broken("</gesmes:Envelope>", "", TODAY);
        static STILL: Broken = Broken("", "", TODAY);
        static LATER: Broken = Broken("", "", "Thu, 31 Dec 2026 15:00:00 GMT");
        let of = |bank: &'static Broken| Ecb::new(bank, bank, "test").rates();
        for bank in [&DECIMALS, &NAMES] {
            let read = of(bank);
            assert_eq!((read.value, read.health), (None, Health::Refused));
        }
        assert_eq!(of(&CUT).health, Health::Good, "every day of it is whole");
        assert_eq!(of(&STILL).health, Health::Good, "Christmas is coming");
        let old = of(&LATER);
        assert_eq!(old.health, Health::Old);
        assert_eq!(old.updated_ms, LATER.now_ms() - 13 * DAY);
        assert!(old.value.is_some());
    }
}
