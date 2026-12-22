// The online widgets' tiles in the dock. Nothing here may import a widget or
// parts.tsx: the dock would load all of them (tiles.test.ts).
import type { ReactNode } from "react";
import { JoinTile, TodayTile, WeekAgendaTile } from "./agendaTiles";
import { BuildTile } from "./buildTile";
import { NetlifyTile, VercelTile } from "./deployTiles";
import { HeadlinesTile, ReadLaterTile, RssTile } from "./feedTiles";
import { DaysTile, HourlyTile, UvTile, WindTile } from "./forecastTiles";
import { ChecksTile, PullsTile, StarsTile, StreakTile } from "./githubTiles";
import { CurrencyConverterTile, ExchangeRatesTile } from "./moneyTiles";
import { BitrateTile, DroppedFramesTile, LiveTimerTile, RecordingTile } from "./obsTiles";
import { HistoryTile, LatencyTile } from "./placeTiles";
import { Picked } from "./keep";
import type { OnlineKind } from "./kinds";
import type { TileProps } from "./tile";
import "./icons";
import "./tiles.css";

const TILES: Record<OnlineKind, (props: TileProps) => ReactNode> = {
  githubStreak: StreakTile,
  githubPulls: PullsTile,
  githubChecks: ChecksTile,
  githubStars: StarsTile,
  liveTimer: LiveTimerTile,
  bitrate: BitrateTile,
  droppedFrames: DroppedFramesTile,
  recording: RecordingTile,
  exchangeRates: ExchangeRatesTile,
  currencyConverter: CurrencyConverterTile,
  headlines: HeadlinesTile,
  rssFeed: RssTile,
  readLater: ReadLaterTile,
  onThisDay: HistoryTile,
  hourlyForecast: HourlyTile,
  fiveDayForecast: DaysTile,
  uvIndex: UvTile,
  wind: WindTile,
  calendarToday: TodayTile,
  weekAgenda: WeekAgendaTile,
  joinMeeting: JoinTile,
  latency: LatencyTile,
  buildStatus: BuildTile,
  vercelDeploys: VercelTile,
  netlifyDeploys: NetlifyTile,
};

/** An online widget's tile in the dock (DockWidgets.tsx). */
export function OnlineTile({ kind, ...tile }: TileProps & { kind: OnlineKind }) {
  const Tile = TILES[kind];
  return (
    <Picked value={tile.core.picked?.[kind]}>
      <Tile {...tile} />
    </Picked>
  );
}
