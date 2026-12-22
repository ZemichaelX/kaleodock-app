//! Turns a calendar's wall-clock times into UTC with Windows' own time
//! zone data (`Windows.Globalization`), which knows the IANA names Google
//! and iCloud write (`America/New_York`). Outlook's Windows names come with
//! their rules inside the feed, so they never reach here.

use std::cell::RefCell;
use std::collections::HashMap;

use windows::Globalization::{Calendar, CalendarIdentifiers, ClockIdentifiers};
use windows::core::HSTRING;

use crate::ical::{Civil, Zones};

/// From 1601 to 1970 in 100 ns ticks.
const EPOCH_TICKS: i64 = 116_444_736_000_000_000;

/// One Windows calendar per zone, made on first use. `None` is the PC's
/// own zone, for floating times and all-day dates.
#[derive(Default)]
pub struct WindowsZones {
    calendars: RefCell<HashMap<String, Option<Calendar>>>,
}

fn calendar(tzid: Option<&str>) -> Option<Calendar> {
    let calendar = Calendar::new().ok()?;
    calendar
        .ChangeCalendarSystem(&CalendarIdentifiers::Gregorian().ok()?)
        .ok()?;
    calendar
        .ChangeClock(&ClockIdentifiers::TwentyFourHour().ok()?)
        .ok()?;
    if let Some(id) = tzid {
        calendar.ChangeTimeZone(&HSTRING::from(id)).ok()?;
    }
    Some(calendar)
}

impl Zones for WindowsZones {
    fn to_utc_ms(&self, tzid: Option<&str>, local: Civil) -> Option<i64> {
        let mut calendars = self.calendars.borrow_mut();
        let calendar = calendars
            .entry(tzid.unwrap_or_default().to_owned())
            .or_insert_with(|| calendar(tzid))
            .as_ref()?;
        // Day 1 first, so a 31st or a 29 February never meets a month or
        // year that lacks it on the way.
        calendar.SetDay(1).ok()?;
        calendar.SetYear(local.year).ok()?;
        calendar.SetMonth(i32::from(local.month)).ok()?;
        calendar.SetDay(i32::from(local.day)).ok()?;
        calendar.SetHour(i32::from(local.hour)).ok()?;
        calendar.SetMinute(i32::from(local.minute)).ok()?;
        calendar.SetSecond(i32::from(local.second)).ok()?;
        calendar.SetNanosecond(0).ok()?;
        let ticks = calendar.GetDateTime().ok()?.UniversalTime;
        Some((ticks - EPOCH_TICKS).div_euclid(10_000))
    }
}
