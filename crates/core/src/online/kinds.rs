//! Which widgets are this lane's. The registry (`widgets.rs`) asks here.

use crate::widgets::WidgetKind;

/// Whether it is an online widget. Each comes with the batch that draws
/// it, so every one here is drawn.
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
            | K::HourlyForecast
            | K::FiveDayForecast
            | K::UvIndex
            | K::Wind
            | K::ExchangeRates
            | K::CurrencyConverter
            | K::Headlines
            | K::RssFeed
            | K::ReadLater
            | K::CalendarToday
            | K::WeekAgenda
            | K::JoinMeeting
            | K::OnThisDay
            | K::Latency
            | K::BuildStatus
            | K::VercelDeploys
            | K::NetlifyDeploys
    )
}

/// Whether it has a dock tile. Every online widget is drawn with one
/// (Figma's Size=Dock).
#[must_use]
pub const fn docks(kind: WidgetKind) -> bool {
    owns(kind)
}
