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

/// What it is called in menus and by Narrator; empty for the other lanes'
/// kinds, which `WidgetKind::name` lists.
#[must_use]
pub const fn name(kind: WidgetKind) -> &'static str {
    use WidgetKind as K;
    match kind {
        K::GithubStreak => "GitHub streak",
        K::GithubPulls => "GitHub PRs",
        K::GithubChecks => "GitHub CI",
        K::GithubStars => "GitHub stars",
        K::LiveTimer => "Live timer",
        K::Bitrate => "Bitrate",
        K::DroppedFrames => "Dropped frames",
        K::Recording => "Recording",
        K::HourlyForecast => "Hourly forecast",
        K::FiveDayForecast => "5-day forecast",
        K::UvIndex => "UV index",
        K::Wind => "Wind",
        K::ExchangeRates => "Exchange rates",
        K::CurrencyConverter => "Currency converter",
        K::Headlines => "Headlines",
        K::RssFeed => "RSS feed",
        K::ReadLater => "Read later",
        K::CalendarToday => "Calendar - Today",
        K::WeekAgenda => "Week agenda",
        K::JoinMeeting => "Join meeting",
        K::OnThisDay => "On this day",
        K::Latency => "Latency",
        K::BuildStatus => "Build status",
        K::VercelDeploys => "Vercel deploys",
        K::NetlifyDeploys => "Netlify deploys",
        _ => "",
    }
}

/// Whether it has a dock tile. Every online widget is drawn with one
/// (Figma's Size=Dock).
#[must_use]
pub const fn docks(kind: WidgetKind) -> bool {
    owns(kind)
}
