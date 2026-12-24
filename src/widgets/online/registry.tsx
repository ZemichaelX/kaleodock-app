import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { BitrateWidget } from "./BitrateWidget";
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
import { NetlifyWidget } from "./NetlifyWidget";
import { StreakWidget } from "./StreakWidget";
import { TodayWidget } from "./TodayWidget";
import { UvWidget } from "./UvWidget";
import { VercelWidget } from "./VercelWidget";
import { WeekAgendaWidget } from "./WeekAgendaWidget";
import { WindWidget } from "./WindWidget";
import type { OnlineCore } from "./core";
import { Picked, prune } from "./keep";
import type { OnlineKind } from "./kinds";
import "./icons";
import "./tiles.css";
import "../styles.css";

export interface FaceProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: OnlineCore;
  /** For tests and the design shots. */
  now?: number | undefined;
}

const FACES: Record<OnlineKind, (props: FaceProps) => ReactNode> = {
  githubStreak: ({ core, ...face }) => <StreakWidget {...face} core={core.github} />,
  githubPulls: ({ core, ...face }) => <PullsWidget {...face} core={core.github} />,
  githubChecks: ({ core, ...face }) => <ChecksWidget {...face} core={core.github} />,
  githubStars: ({ core, ...face }) => <StarsWidget {...face} core={core.github} />,
  liveTimer: ({ core, ...face }) => <LiveTimerWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
  bitrate: ({ core, ...face }) => <BitrateWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
  droppedFrames: ({ core, ...face }) => <DroppedFramesWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
  recording: ({ core, ...face }) => <RecordingWidget {...face} core={core.obs} takeKeyboard={core.takeKeyboard} />,
  exchangeRates: ({ core, ...face }) => <ExchangeRatesWidget {...face} core={core.money} takeKeyboard={core.takeKeyboard} />,
  currencyConverter: ({ core, ...face }) => <CurrencyConverterWidget {...face} core={core.money} takeKeyboard={core.takeKeyboard} />,
  headlines: ({ core, ...face }) => <HeadlinesWidget {...face} core={core.feeds} takeKeyboard={core.takeKeyboard} />,
  rssFeed: ({ core, ...face }) => <RssWidget {...face} core={core.feeds} takeKeyboard={core.takeKeyboard} />,
  readLater: ({ core, ...face }) => <ReadLaterWidget {...face} core={core.feeds} takeKeyboard={core.takeKeyboard} />,
  onThisDay: ({ core, ...face }) => <HistoryWidget {...face} core={core.history} />,
  hourlyForecast: ({ core, ...face }) => <HourlyWidget {...face} core={core.weather} />,
  fiveDayForecast: ({ core, ...face }) => <DaysWidget {...face} core={core.weather} />,
  uvIndex: ({ core, ...face }) => <UvWidget {...face} core={core.weather} />,
  wind: ({ core, ...face }) => <WindWidget {...face} core={core.weather} />,
  calendarToday: ({ core, ...face }) => <TodayWidget {...face} core={core.meetings} />,
  weekAgenda: ({ core, ...face }) => <WeekAgendaWidget {...face} core={core.meetings} />,
  joinMeeting: ({ core, ...face }) => <JoinWidget {...face} core={core.meetings} />,
  latency: ({ core, ...face }) => <LatencyWidget {...face} core={core.latency} takeKeyboard={core.takeKeyboard} />,
  buildStatus: ({ core, ...face }) => <BuildWidget {...face} core={core.github} />,
  vercelDeploys: ({ core, ...face }) => <VercelWidget {...face} core={core.vercel} takeKeyboard={core.takeKeyboard} />,
  netlifyDeploys: ({ core, ...face }) => <NetlifyWidget {...face} core={core.netlify} />,
};

/** An online widget's face on the desktop, for the shell's frame (Desktop.tsx). */
export function OnlineFace({ kind, ...face }: FaceProps & { kind: OnlineKind }) {
  const Face = FACES[kind];
  return (
    <Picked value={face.core.picked?.[kind]}>
      <Face {...face} />
    </Picked>
  );
}

/** Forgets what removed widgets kept (a repository). */
export function pruneOnline(items: readonly { id: number }[], held: readonly number[]): void {
  prune([...items.map((item) => item.id), ...held]);
}
