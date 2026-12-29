//! When the clock on the wall shows a time. An alarm for 07:00 is for the
//! clock's 07:00 wherever the PC is by then, so its moment is worked out
//! from the local day and time when it is needed, not kept.
//!
//! A `wall` is a local day and time in milliseconds, as if the clock were
//! UTC's. The page does the same (src/zone/moments.ts), and both are tested
//! on the same days.

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// The moments, in milliseconds since 1970, at which the clock shows
/// `wall`: one, or two on the day the clocks go back. On the day they go
/// forward past it, the moment they do: 02:30 is 03:00 then. `shown` is what
/// the clock shows at a moment.
pub fn moments(wall: i64, shown: impl Fn(i64) -> i64) -> Vec<i64> {
    // A day either side of it, whatever the zone does then has not begun or
    // is over.
    let ahead = |at: i64| shown(at) - at;
    let (before, after) = (ahead(wall - DAY), ahead(wall + DAY));
    let mut found: Vec<i64> = [wall - before, wall - after]
        .into_iter()
        .filter(|at| shown(*at) == wall)
        .collect();
    found.sort_unstable();
    found.dedup();
    if found.is_empty() {
        // Passed over: the first minute that shows later.
        let (mut early, mut late) = (wall - before.max(after), wall - before.min(after));
        while late - early > MINUTE {
            let middle = early + (late - early) / MINUTE / 2 * MINUTE;
            if shown(middle) > wall {
                late = middle;
            } else {
                early = middle;
            }
        }
        found.push(late);
    }
    found
}

/// Where a ring planned for `at`, when the clock shows `wall`, belongs in
/// the zone the PC is in now: there still, or at the next moment that shows
/// it. None if the clock went past it.
pub fn moved(at: i64, wall: i64, now: i64, shown: impl Fn(i64) -> i64) -> Option<i64> {
    let moments = moments(wall, shown);
    if moments.contains(&at) {
        return Some(at);
    }
    moments.into_iter().find(|at| *at > now)
}

/// Whether a page's clock is in the zone the PC is in: at each moment it
/// tells of (minutes since 1970), as many minutes ahead of UTC.
pub fn agrees(seen: &[(u32, i32)], shown: impl Fn(i64) -> i64) -> bool {
    seen.iter().all(|&(at, ahead)| {
        let at = i64::from(at) * MINUTE;
        shown(at) - at == i64::from(ahead) * MINUTE
    })
}

/// The browser's name for a zone that is `ahead` of UTC all year, by whole
/// hours. The sign in it is turned round, as the zone data has it.
#[must_use]
pub fn without_summer(ahead: i64) -> Option<String> {
    let hours = ahead / (60 * MINUTE);
    let named = ahead % (60 * MINUTE) == 0 && (-12..=14).contains(&hours);
    named.then(|| match -hours {
        0 => "Etc/GMT".to_owned(),
        hours => format!("Etc/GMT{hours:+}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * MINUTE;

    fn wall(month: i64, day: i64, hour: i64, minute: i64) -> i64 {
        crate::ical::days_from_civil(2026, month, day) * DAY + hour * HOUR + minute * MINUTE
    }

    /// Berlin in 2026: an hour ahead, two from 29 March to 25 October, 01:00 UTC.
    fn berlin(at: i64) -> i64 {
        let summer = (wall(3, 29, 1, 0)..wall(10, 25, 1, 0)).contains(&at);
        at + if summer { 2 * HOUR } else { HOUR }
    }

    #[test]
    fn a_page_agrees_only_when_it_is_in_the_zone_all_year() {
        let minutes = |month| u32::try_from(wall(month, 1, 0, 0) / MINUTE).unwrap_or(0);
        let (january, july) = (minutes(1), minutes(7));
        assert!(agrees(&[(january, 60), (july, 120)], berlin));
        // Still in UTC, as after a change that the browser missed.
        assert!(!agrees(&[(january, 0), (july, 0)], berlin));
        // Lagos is Berlin's time only in winter.
        assert!(!agrees(&[(january, 60), (july, 60)], berlin));
        assert!(agrees(&[(january, 540), (july, 540)], tokyo));
    }

    #[test]
    fn a_zone_that_never_changes_its_clocks_has_a_name_by_its_hours() {
        assert_eq!(without_summer(9 * HOUR).as_deref(), Some("Etc/GMT-9"));
        assert_eq!(without_summer(-5 * HOUR).as_deref(), Some("Etc/GMT+5"));
        assert_eq!(without_summer(0).as_deref(), Some("Etc/GMT"));
        assert_eq!(without_summer(330 * MINUTE), None);
        assert_eq!(without_summer(15 * HOUR), None);
    }

    fn tokyo(at: i64) -> i64 {
        at + 9 * HOUR
    }

    #[test]
    fn a_time_has_its_moment_in_each_zone() {
        let seven = wall(12, 22, 7, 0);
        assert_eq!(moments(seven, berlin), [wall(12, 22, 6, 0)]);
        assert_eq!(moments(seven, tokyo), [wall(12, 21, 22, 0)]);
    }

    #[test]
    fn a_time_the_clocks_pass_over_is_when_they_do() {
        for minute in [0, 1, 30, 59] {
            assert_eq!(moments(wall(3, 29, 2, minute), berlin), [wall(3, 29, 1, 0)]);
        }
        assert_eq!(moments(wall(3, 29, 1, 59), berlin), [wall(3, 29, 0, 59)]);
        assert_eq!(moments(wall(3, 29, 3, 0), berlin), [wall(3, 29, 1, 0)]);
    }

    #[test]
    fn a_time_that_comes_twice_has_two_moments() {
        let twice = [wall(10, 25, 0, 30), wall(10, 25, 1, 30)];
        assert_eq!(moments(wall(10, 25, 2, 30), berlin), twice);
        assert_eq!(moments(wall(10, 25, 1, 59), berlin), [wall(10, 24, 23, 59)]);
        assert_eq!(moments(wall(10, 25, 3, 0), berlin), [wall(10, 25, 2, 0)]);
    }

    #[test]
    fn a_ring_moves_with_the_pc_and_not_without() {
        let seven = wall(12, 22, 7, 0);
        let (there, here) = (wall(12, 21, 22, 0), wall(12, 22, 6, 0));
        let evening = wall(12, 21, 18, 0);
        assert_eq!(moved(here, seven, evening, berlin), Some(here));
        assert_eq!(moved(here, seven, evening, tokyo), Some(there));
        // It is past seven in Tokyo already.
        assert_eq!(moved(here, seven, there + MINUTE, tokyo), None);
        // Either of the two half past twos is right, so the later one stays.
        let later = wall(10, 25, 1, 30);
        assert_eq!(moved(later, wall(10, 25, 2, 30), 0, berlin), Some(later));
    }
}
