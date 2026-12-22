import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { BitrateWidget } from "./BitrateWidget";
import { BuildTile } from "./buildTile";
import { BuildWidget } from "./BuildWidget";
import { ChecksWidget } from "./ChecksWidget";
import { CurrencyConverterWidget } from "./CurrencyConverterWidget";
import { DaysWidget } from "./DaysWidget";
import { DroppedFramesWidget } from "./DroppedFramesWidget";
import { ExchangeRatesWidget } from "./ExchangeRatesWidget";
import { HeadlinesWidget } from "./HeadlinesWidget";
import { HistoryWidget } from "./HistoryWidget";
import { HourlyWidget } from "./HourlyWidget";
import { JoinWidget } from "./JoinWidget";
import { LatencyWidget } from "./LatencyWidget";
import { LiveTimerWidget } from "./LiveTimerWidget";
import { PullsWidget } from "./PullsWidget";
import { ReadLaterWidget } from "./ReadLaterWidget";
import { RecordingWidget } from "./RecordingWidget";
import { RssWidget } from "./RssWidget";
import { StarsWidget } from "./StarsWidget";
import { StreakWidget } from "./StreakWidget";
import { TodayWidget } from "./TodayWidget";
import { UvWidget } from "./UvWidget";
import { WeekAgendaWidget } from "./WeekAgendaWidget";
import { WindWidget } from "./WindWidget";
import { JoinTile, TodayTile, WeekAgendaTile } from "./agendaTiles";
import type { OnlineCore } from "./core";
import { HeadlinesTile, ReadLaterTile, RssTile } from "./feedTiles";
import { DaysTile, HourlyTile, UvTile, WindTile } from "./forecastTiles";
import { prune } from "./keep";
import { CurrencyConverterTile, ExchangeRatesTile } from "./moneyTiles";
import { BitrateTile, DroppedFramesTile, LiveTimerTile, RecordingTile } from "./obsTiles";
import { HistoryTile, LatencyTile } from "./placeTiles";
import { ChecksTile, PullsTile, StarsTile, StreakTile } from "./tiles";
import type { TileProps } from "./tiles";
import "./online.css";

export interface FaceProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: OnlineCore;
  /** For tests and the design shots. */
  now?: number | undefined;
}

interface Entry {
  /** As the menus and Narrator say it. */
  name: string;
  /**
   * Not there until the widget is built; menus don't offer it before
   * (crates/core/src/online/kinds.rs `ready`).
   */
  Face?: (props: FaceProps) => ReactNode;
  Tile?: (props: TileProps) => ReactNode;
}

/** Every widget of this folder, by its kind (kaleo-core widgets.rs `WidgetKind`). */
export const ONLINE = {
  githubStreak: {
    name: "GitHub streak",
    Face: ({ core, ...face }) => <StreakWidget {...face} core={core.github} />,
    Tile: StreakTile,
  },
  githubPulls: {
    name: "GitHub PRs",
    Face: ({ core, ...face }) => <PullsWidget {...face} core={core.github} />,
    Tile: PullsTile,
  },
  githubChecks: {
    name: "GitHub CI",
    Face: ({ core, ...face }) => <ChecksWidget {...face} core={core.github} />,
    Tile: ChecksTile,
  },
  githubStars: {
    name: "GitHub stars",
    Face: ({ core, ...face }) => <StarsWidget {...face} core={core.github} />,
    Tile: StarsTile,
  },
  liveTimer: {
    name: "Live timer",
    Face: ({ core, ...face }) => <LiveTimerWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
    Tile: LiveTimerTile,
  },
  bitrate: {
    name: "Bitrate",
    Face: ({ core, ...face }) => <BitrateWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
    Tile: BitrateTile,
  },
  droppedFrames: {
    name: "Dropped frames",
    Face: ({ core, ...face }) => <DroppedFramesWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
    Tile: DroppedFramesTile,
  },
  recording: {
    name: "Recording",
    Face: ({ core, ...face }) => <RecordingWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
    Tile: RecordingTile,
  },
  exchangeRates: {
    name: "Exchange rates",
    Face: ({ core, ...face }) => <ExchangeRatesWidget {...face} core={core.money} takeKeyboard={core.takeKeyboard} />,
    Tile: ExchangeRatesTile,
  },
  currencyConverter: {
    name: "Currency converter",
    Face: ({ core, ...face }) => <CurrencyConverterWidget {...face} core={core.money} takeKeyboard={core.takeKeyboard} />,
    Tile: CurrencyConverterTile,
  },
  headlines: {
    name: "Headlines",
    Face: ({ core, ...face }) => <HeadlinesWidget {...face} core={core.feeds} takeKeyboard={core.takeKeyboard} />,
    Tile: HeadlinesTile,
  },
  rssFeed: {
    name: "RSS feed",
    Face: ({ core, ...face }) => <RssWidget {...face} core={core.feeds} takeKeyboard={core.takeKeyboard} />,
    Tile: RssTile,
  },
  readLater: {
    name: "Read later",
    Face: ({ core, ...face }) => <ReadLaterWidget {...face} core={core.feeds} takeKeyboard={core.takeKeyboard} />,
    Tile: ReadLaterTile,
  },
  onThisDay: {
    name: "On this day",
    Face: ({ core, ...face }) => <HistoryWidget {...face} core={core.history} />,
    Tile: HistoryTile,
  },
  hourlyForecast: {
    name: "Hourly forecast",
    Face: ({ core, ...face }) => <HourlyWidget {...face} core={core.weather} />,
    Tile: HourlyTile,
  },
  fiveDayForecast: {
    name: "5-day forecast",
    Face: ({ core, ...face }) => <DaysWidget {...face} core={core.weather} />,
    Tile: DaysTile,
  },
  uvIndex: {
    name: "UV index",
    Face: ({ core, ...face }) => <UvWidget {...face} core={core.weather} />,
    Tile: UvTile,
  },
  wind: {
    name: "Wind",
    Face: ({ core, ...face }) => <WindWidget {...face} core={core.weather} />,
    Tile: WindTile,
  },
  calendarToday: {
    name: "Calendar - Today",
    Face: ({ core, ...face }) => <TodayWidget {...face} core={core.meetings} />,
    Tile: TodayTile,
  },
  weekAgenda: {
    name: "Week agenda",
    Face: ({ core, ...face }) => <WeekAgendaWidget {...face} core={core.meetings} />,
    Tile: WeekAgendaTile,
  },
  joinMeeting: {
    name: "Join meeting",
    Face: ({ core, ...face }) => <JoinWidget {...face} core={core.meetings} />,
    Tile: JoinTile,
  },
  latency: {
    name: "Latency",
    Face: ({ core, ...face }) => <LatencyWidget {...face} core={core.latency} takeKeyboard={core.takeKeyboard} />,
    Tile: LatencyTile,
  },
  buildStatus: {
    name: "Build status",
    Face: ({ core, ...face }) => <BuildWidget {...face} core={core.builds} takeKeyboard={core.takeKeyboard} />,
    Tile: BuildTile,
  },
} satisfies Record<string, Entry>;

export type OnlineKind = keyof typeof ONLINE;

const entryOf = (kind: OnlineKind): Entry => ONLINE[kind];

export function isOnline(kind: string): kind is OnlineKind {
  return Object.hasOwn(ONLINE, kind);
}

/** An online widget's face on the desktop, for the shell's frame (Desktop.tsx). */
export function OnlineFace({ kind, ...face }: FaceProps & { kind: OnlineKind }) {
  const { Face } = entryOf(kind);
  return Face ? <Face {...face} /> : null;
}

/** An online widget's tile in the dock (DockWidgets.tsx). */
export function OnlineTile({ kind, ...tile }: TileProps & { kind: OnlineKind }) {
  const { Tile } = entryOf(kind);
  return Tile ? <Tile {...tile} /> : null;
}

/** Forgets what removed widgets kept (a repository). */
export function pruneOnline(items: readonly { id: number }[]): void {
  prune(items.map((item) => item.id));
}
