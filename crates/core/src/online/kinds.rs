//! Which widgets are this lane's, and which of them the app draws so far.
//! The registry (`widgets.rs`) asks here, so turning one on is a change to
//! this file alone.

use crate::widgets::WidgetKind;

/// Every online widget.
#[must_use]
pub const fn owns(kind: WidgetKind) -> bool {
    use WidgetKind as K;
    matches!(
        kind,
        K::GithubStreak
            | K::GithubPulls
            | K::GithubChecks
            | K::GithubStars
            | K::LiveTimer
            | K::Bitrate
            | K::DroppedFrames
            | K::Recording
            | K::ExchangeRates
            | K::CurrencyConverter
            | K::Headlines
            | K::RssFeed
            | K::ReadLater
            | K::OnThisDay
            | K::HourlyForecast
            | K::FiveDayForecast
            | K::UvIndex
            | K::Wind
            | K::CalendarToday
            | K::WeekAgenda
            | K::JoinMeeting
            | K::Latency
            | K::BuildStatus
    )
}

/// Whether the app draws it: menus offer only these.
#[must_use]
pub const fn ready(kind: WidgetKind) -> bool {
    use WidgetKind as K;
    matches!(
        kind,
        K::GithubStreak
            | K::GithubPulls
            | K::GithubChecks
            | K::GithubStars
            | K::LiveTimer
            | K::Bitrate
            | K::DroppedFrames
            | K::Recording
            | K::ExchangeRates
            | K::CurrencyConverter
            | K::Headlines
            | K::RssFeed
            | K::ReadLater
            | K::HourlyForecast
            | K::FiveDayForecast
            | K::UvIndex
            | K::Wind
            | K::CalendarToday
            | K::WeekAgenda
            | K::JoinMeeting
            | K::OnThisDay
            | K::Latency
            | K::BuildStatus
    )
}

/// Whether it has a dock tile. Every online widget is drawn with one
/// (Figma's Size=Dock).
#[must_use]
pub const fn docks(kind: WidgetKind) -> bool {
    owns(kind) && ready(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_offer_what_is_drawn_and_nothing_else() {
        assert!(WidgetKind::GithubStreak.offered() && WidgetKind::GithubStreak.docks());
        assert!(WidgetKind::Weather.offered());
        for kind in WidgetKind::ALL {
            assert!(!ready(kind) || owns(kind), "{} isn't ours", kind.name());
            assert_eq!(kind.offered(), !owns(kind) || ready(kind));
        }
    }
}
