// Every widget of this folder, by its kind (kaleo-core widgets.rs
// `WidgetKind`), as the menus and Narrator say it. No widget and no tile is
// loaded for it.
export const ONLINE_NAMES = {
  githubStreak: "GitHub streak",
  githubPulls: "GitHub PRs",
  githubChecks: "GitHub CI",
  githubStars: "GitHub stars",
  liveTimer: "Live timer",
  bitrate: "Bitrate",
  droppedFrames: "Dropped frames",
  recording: "Recording",
  exchangeRates: "Exchange rates",
  currencyConverter: "Currency converter",
  headlines: "Headlines",
  rssFeed: "RSS feed",
  readLater: "Read later",
  onThisDay: "On this day",
  hourlyForecast: "Hourly forecast",
  fiveDayForecast: "5-day forecast",
  uvIndex: "UV index",
  wind: "Wind",
  calendarToday: "Calendar - Today",
  weekAgenda: "Week agenda",
  joinMeeting: "Join meeting",
  latency: "Latency",
  buildStatus: "Build status",
  vercelDeploys: "Vercel deploys",
  netlifyDeploys: "Netlify deploys",
} as const satisfies Record<string, string>;

export type OnlineKind = keyof typeof ONLINE_NAMES;

export function isOnline(kind: string): kind is OnlineKind {
  return Object.hasOwn(ONLINE_NAMES, kind);
}
