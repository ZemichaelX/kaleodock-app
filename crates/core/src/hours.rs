//! Hours of the day that come back every day: a Scene's own times, quiet
//! hours. Pure logic: the caller says what time it is, in local minutes
//! since the start of 1970 (`win::clock::local_minutes`).

const DAY: u32 = 24 * 60;

/// When the hours that hold `now` began. `from` and `to` are minutes since
/// midnight; `to` before `from` is the next day. `None` outside them, and
/// for the same time twice, which is no hours at all.
///
/// Tonight's 22:00 and tomorrow's are two answers, so what the user turned
/// down in one night says nothing about the next, also on a PC that was off
/// in between.
#[must_use]
pub fn began(now: u32, from: u32, to: u32) -> Option<u32> {
    let (from, to, minute) = (from % DAY, to % DAY, now % DAY);
    let midnight = now - minute;
    let holds = if from <= to {
        (from..to).contains(&minute)
    } else {
        minute >= from || minute < to
    };
    if !holds {
        return None;
    }
    if minute >= from {
        Some(midnight + from)
    } else {
        // Before midnight, so the day before.
        Some(midnight.saturating_sub(DAY) + from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Some day; the next one is a `DAY` later.
    const TODAY: u32 = 20_000 * DAY;
    const NIGHT: (u32, u32) = (22 * 60, 7 * 60);

    fn night(now: u32) -> Option<u32> {
        began(now, NIGHT.0, NIGHT.1)
    }

    #[test]
    fn a_night_is_one_until_its_end() {
        let start = TODAY + 22 * 60;
        assert_eq!(night(start - 1), None);
        assert_eq!(night(start), Some(start));
        assert_eq!(night(TODAY + DAY), Some(start), "at midnight");
        assert_eq!(night(TODAY + DAY + 7 * 60 - 1), Some(start));
        assert_eq!(night(TODAY + DAY + 7 * 60), None);
    }

    #[test]
    fn the_next_night_is_another() {
        let late = TODAY + 23 * 60;
        assert_ne!(night(late), night(late + DAY));
        assert_ne!(night(late), night(late + 7 * DAY));
    }

    #[test]
    fn hours_within_a_day() {
        let hours = |minute| began(TODAY + minute, 9 * 60, 17 * 60);
        assert_eq!(hours(9 * 60 - 1), None);
        assert_eq!(hours(12 * 60), Some(TODAY + 9 * 60));
        assert_eq!(hours(17 * 60), None);
    }

    #[test]
    fn the_same_time_twice_is_never() {
        assert!((0..DAY).all(|minute| began(TODAY + minute, 60, 60).is_none()));
    }
}
