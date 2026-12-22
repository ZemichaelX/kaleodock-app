//! How much of its first capacity the battery still holds, for the Battery
//! health widget. The figure itself comes from the battery's driver. The
//! capacities and their history come from Windows' own battery report
//! (`powercfg /batteryreport`), which any user may ask for: it is made at
//! most once a day and only for a widget that shows it, read, and deleted
//! at once. Nothing else in it is looked at.

/// The battery, now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capacity {
    /// 0 to 100.
    pub health: u8,
    pub cycles: Option<u32>,
    pub report: Option<Report>,
}

/// What Windows' report says of the battery.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// When it was made, in milliseconds since 1970.
    pub at: i64,
    /// In thousandths of a watt-hour.
    pub full: u32,
    pub designed: u32,
    pub cycles: Option<u32>,
    /// The health over the last year, oldest first.
    pub history: Vec<(i64, u8)>,
}

const DAY: i64 = 86_400_000;
const YEAR: i64 = 366 * DAY;

/// The first battery of the report and the last year of its history.
fn parse(xml: &str, at: i64) -> Option<Report> {
    let battery = between(xml, "<Batteries", "</Batteries>")?;
    let battery = between(battery, "<Battery>", "</Battery>")
        .or_else(|| between(battery, "<Battery ", "</Battery>"))?;
    let number = |name: &str| -> Option<u32> {
        between(battery, &format!("<{name}>"), "<")?
            .trim()
            .parse()
            .ok()
    };
    let (designed, full) = (number("DesignCapacity")?, number("FullChargeCapacity")?);
    if designed == 0 || full == 0 {
        return None;
    }
    let mut history: Vec<(i64, u8)> = xml
        .split("<HistoryEntry ")
        .skip(1)
        .filter_map(|entry| {
            let entry = entry.split('>').next()?;
            let value = |name: &str| between(entry, &format!(" {name}=\""), "\"");
            // The first name follows the tag's directly.
            let date = value("StartDate").or_else(|| between(entry, "StartDate=\"", "\""))?;
            let from = day(date)?;
            let full = value("FullChargeCapacity")?.parse().ok()?;
            let designed = value("DesignCapacity")?.parse().ok()?;
            Some((from, kaleo_core::battery::health(designed, full)?))
        })
        .filter(|(from, _)| (0..=YEAR).contains(&(at - from)))
        .collect();
    history.sort_unstable();
    Some(Report {
        at,
        full,
        designed,
        cycles: number("CycleCount").filter(|cycles| *cycles > 0),
        history,
    })
}

/// The text after the first `start`, up to the next `end`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(start)?;
    rest.split_once(end).map(|(inside, _)| inside)
}

/// The start of "2026-12-05T00:00:00", in milliseconds since 1970.
fn day(date: &str) -> Option<i64> {
    let mut parts = date.get(..10)?.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days since 1970 by the calendar that starts its years in March.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    Some(days * DAY)
}

#[cfg(windows)]
pub use system::read;

#[cfg(windows)]
mod system {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::{Mutex, PoisonError};

    use kaleo_core::win::power;
    use tracing::{debug, warn};

    use super::{Capacity, DAY, Report, parse};
    use crate::local::ring::now;

    /// The driver is asked again after this long: it changes over months.
    const ASK_EVERY: i64 = 30 * 60_000;
    /// `CREATE_NO_WINDOW`
    const NO_WINDOW: u32 = 0x0800_0000;

    #[derive(Default)]
    struct Kept {
        wear: Option<(i64, Option<power::Wear>)>,
        report: Option<(i64, Option<Report>)>,
    }

    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

    /// The battery, or none on a PC without. `report` asks for the
    /// capacities and their history too, which takes Windows a second or
    /// two once a day: not for the main thread.
    pub fn read(report: bool) -> Option<Capacity> {
        // Held while it reads, so that two widgets make one report.
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = kept.get_or_insert_default();
        let at = now();
        let wear = match kept.wear {
            Some((asked, wear)) if (0..ASK_EVERY).contains(&(at - asked)) => wear,
            _ => {
                let wear = power::wear();
                kept.wear = Some((at, wear));
                wear
            }
        }?;
        if report
            && kept
                .report
                .as_ref()
                .is_none_or(|(made, _)| !(0..DAY).contains(&(at - made)))
        {
            kept.report = Some((at, make(at)));
        }
        let report = kept
            .report
            .as_ref()
            .and_then(|(_, report)| report.clone())
            .filter(|_| report);
        Some(Capacity {
            health: wear.health,
            cycles: wear
                .cycles
                .or_else(|| report.as_ref().and_then(|report| report.cycles)),
            report,
        })
    }

    /// A file that is gone when this is dropped: the report names the
    /// battery's maker and serial number.
    struct Leftover(PathBuf);

    impl Drop for Leftover {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn make(at: i64) -> Option<Report> {
        let root = std::env::var_os("SystemRoot")?;
        let powercfg = PathBuf::from(root).join("System32").join("powercfg.exe");
        let name = format!("kaleo-dock-battery-{}.xml", std::process::id());
        let file = Leftover(std::env::temp_dir().join(name));
        let made = Command::new(powercfg)
            .args(["/batteryreport", "/xml", "/duration", "1", "/output"])
            .arg(&file.0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(NO_WINDOW)
            .status()
            .inspect_err(|err| warn!(%err, "battery: no report from Windows"))
            .ok()?;
        let xml = std::fs::read(&file.0).ok()?;
        let report = parse(&text(&xml), at);
        debug!(
            done = made.success(),
            read = report.is_some(),
            "battery: Windows' report"
        );
        report
    }

    /// The report's text, whichever of the two ways Windows wrote it.
    fn text(bytes: &[u8]) -> String {
        if let Some(wide) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            let units: Vec<u16> = wide
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            return String::from_utf16_lossy(&units);
        }
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<BatteryReport xmlns="http://schemas.microsoft.com/battery/2012">
  <Batteries>
    <Battery>
      <Id>DELL</Id>
      <SerialNumber>42</SerialNumber>
      <DesignCapacity>57800</DesignCapacity>
      <FullChargeCapacity>52600</FullChargeCapacity>
      <CycleCount>214</CycleCount>
    </Battery>
  </Batteries>
  <History>
    <HistoryEntry StartDate="2024-01-01T00:00:00" DesignCapacity="57800" FullChargeCapacity="57800" CycleCount="0" />
    <HistoryEntry StartDate="2026-06-01T00:00:00" LocalStartDate="2026-05-31T17:00:00" DesignCapacity="57800" FullChargeCapacity="54000" CycleCount="150" />
    <HistoryEntry LocalStartDate="2026-03-01T01:00:00" StartDate="2026-03-01T00:00:00" DesignCapacity="57800" FullChargeCapacity="55500" CycleCount="120" />
    <HistoryEntry StartDate="2026-07-01T00:00:00" DesignCapacity="0" FullChargeCapacity="0" CycleCount="0" />
  </History>
</BatteryReport>"#;

    #[test]
    fn the_report_gives_the_battery_and_its_last_year() {
        let at = day("2026-12-05").unwrap_or_default();
        let report = parse(REPORT, at).unwrap_or_default();
        assert_eq!((report.full, report.designed), (52_600, 57_800));
        assert_eq!(report.cycles, Some(214));
        assert_eq!(
            report.history,
            [
                (day("2026-03-01").unwrap_or_default(), 96),
                (day("2026-06-01").unwrap_or_default(), 93)
            ]
        );
    }

    #[test]
    fn a_report_without_a_battery_is_none() {
        assert_eq!(
            parse("<BatteryReport><Batteries></Batteries></BatteryReport>", 0),
            None
        );
        assert_eq!(parse("", 0), None);
    }

    #[test]
    fn dates_become_days_since_1970() {
        assert_eq!(day("1970-01-01"), Some(0));
        assert_eq!(day("2000-02-29T00:00:00"), Some(11_016 * DAY));
        assert_eq!(day("2026-12-05T10:00:00"), Some(20_792 * DAY));
        assert_eq!(day("soon"), None);
        assert_eq!(day("2026-13-05"), None);
    }
}
