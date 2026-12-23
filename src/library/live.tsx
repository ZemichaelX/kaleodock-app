// What a widget that waits for space goes on doing. Nothing runs unseen: its
// row says so, from what the widget's own face reads (the page's storage, or
// the core), as that face isn't drawn.
import type { ReactNode } from "react";
import { useEffect, useState } from "react";
import type { CalendarView, WidgetKind } from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import {
  isFocusKey,
  left as focusLeft,
  load as loadFocus,
  running as focusRuns,
  settle,
} from "../widgets/focus";
import {
  alarmStore,
  comingRings,
  ringingNow,
} from "../widgets/local/alarms";
import { STAND_EVERY, breakStore } from "../widgets/local/breaks";
import { eveningStore, nightsOf } from "../widgets/local/evening";
import { EVERY as EYES_EVERY } from "../widgets/local/eyes";
import { homeStore } from "../widgets/local/home";
import { useAnswers } from "../widgets/local/rings";
import { useStore } from "../widgets/local/store";
import { useTick } from "../widgets/local/ticker";
import { clockOf, left, running, timerStore } from "../widgets/local/timers";
import { warmWhen } from "../widgets/local/warm";
import { today, waterStore } from "../widgets/local/water";
import { MINUTE, midnight, timeText } from "../widgets/local/when";
import {
  elapsed,
  keyOf as watchKey,
  load as loadWatch,
  running as watchRuns,
} from "../widgets/stopwatch";
import { useReading } from "../widgets/useReading";
import type { Doing } from "./core";

export interface Live {
  /** "12:40 left", or null while it does nothing. */
  text: string | null;
  /** An alarm that rings now, and can be stopped. */
  rings?: boolean;
}

interface LiveProps {
  id: number;
  calendar: CalendarView;
  doing: Doing;
  children: (live: Live) => ReactNode;
}

const every = (ms: number) => `every ${String(ms / MINUTE)} min`;

function TimerLive({ id, children }: LiveProps) {
  const [timers] = useStore(timerStore, id, undefined);
  const going = (at: number) => timers.filter((timer) => running(timer, at));
  const now = useTick((at) => (going(at).length > 0 ? "second" : null), undefined);
  const [first, ...more] = going(now).sort((a, b) => left(a, now) - left(b, now));
  if (!first) return children({ text: null });
  const others = more.length > 0 ? `, +${String(more.length)} more` : "";
  return children({ text: `${clockOf(left(first, now))} left${others}` });
}

/** What `load` reads, again whenever another page saves under a key of its own. */
function useSaved<T>(load: () => T, mine: (key: string | null) => boolean): T {
  const [saved, setSaved] = useState(load);
  useEffect(() => {
    const hear = (event: StorageEvent) => {
      if (event.key === null || mine(event.key)) setSaved(load);
    };
    window.addEventListener("storage", hear);
    return () => {
      window.removeEventListener("storage", hear);
    };
  });
  return saved;
}

function StopwatchLive({ id, children }: LiveProps) {
  const watch = useSaved(
    () => loadWatch(id),
    (key) => key === watchKey(id),
  );
  const now = useTick(watchRuns(watch) ? "second" : null, undefined);
  // Whole seconds that have passed; `clockOf` rounds up, for time left.
  const passed = Math.floor(elapsed(watch, now) / 1000) * 1000;
  return children({ text: watchRuns(watch) ? clockOf(passed) : null });
}

function FocusLive({ id, children }: LiveProps) {
  const saved = useSaved(() => loadFocus(id, Date.now()), isFocusKey);
  const now = useTick((at) => (focusRuns(settle(saved, at)) ? "second" : null), undefined);
  const focus = settle(saved, now);
  if (!focusRuns(focus)) return children({ text: null });
  const time = `${clockOf(focusLeft(focus, now))} left`;
  return children({ text: focus.phase === "break" ? `break, ${time}` : time });
}

function AlarmLive({ id, calendar, doing, children }: LiveProps) {
  const [alarms] = useStore(alarmStore, id, undefined);
  // The widgets' page may be let go, so this one keeps the answer as well.
  useAnswers(id, doing.alarm);
  const now = useTick("minute", undefined);
  if (ringingNow(alarms, now)) return children({ text: "ringing", rings: true });
  const next = comingRings(alarms, now)[0];
  return children({ text: next ? `next at ${timeText(calendar, next.at)}` : null });
}

function KeepAwakeLive({ calendar, doing, children }: LiveProps) {
  const view = useCoreValue(doing.keepAwake.read, doing.keepAwake.listen);
  if (!view?.on) return children({ text: null });
  if (view.paused) return children({ text: "paused until you plug in" });
  return children({
    text: view.untilMs ? `on until ${timeText(calendar, view.untilMs)}` : "on",
  });
}

const same = () => null;

function WarmLive({ calendar, doing, children }: LiveProps) {
  const view = useReading(doing.readWarm, null, same, undefined);
  const [evening] = useStore(eveningStore, 0, undefined);
  const [home] = useStore(homeStore, 0, undefined);
  const now = useTick("minute", undefined);
  if (!view) return children({ text: null });
  const when = warmWhen(calendar, view.on, nightsOf(evening, home, midnight(now)), now);
  if (view.on) return children({ text: when ? `on ${when}` : "on" });
  if (when) return children({ text: `turns on ${when}` });
  // The city its sunset is for is the widget's to find.
  return children({ text: evening.mode === "sun" ? "turns on at sunset" : null });
}

function BreakLive({ id, children }: LiveProps) {
  const [breaks] = useStore(breakStore, id, undefined);
  return children({ text: every(breaks.every * MINUTE) });
}

function WaterLive({ children }: LiveProps) {
  const [water] = useStore(waterStore, 0, undefined);
  const now = useTick("minute", undefined);
  // It asks for no more once the day's glasses are in.
  return children({ text: today(water, now).length < water.goal ? "reminders on" : null });
}

const nothing = () => Promise.resolve(null);

function SleepLive({ calendar, doing, children }: LiveProps) {
  const sleep = useReading(doing.readSleep ?? nothing, null, same, undefined);
  const now = useTick("minute", undefined);
  const to = sleep?.on?.to ?? 0;
  return children({ text: to > now ? `pauses the music at ${timeText(calendar, to)}` : null });
}

function QuietLive({ calendar, doing, children }: LiveProps) {
  const quiet = useReading(doing.readQuietUntil ?? nothing, null, same, undefined);
  const now = useTick("minute", undefined);
  const to = quiet?.until?.to ?? 0;
  return children({ text: to > now ? `on until ${timeText(calendar, to)}` : null });
}

function ClipsLive({ doing: { clips }, children }: LiveProps) {
  const [paused, setPaused] = useState<boolean | null>(null);
  useEffect(() => {
    if (!clips) return undefined;
    let gone = false;
    let stop: (() => void) | undefined;
    const read = () => {
      void clips.paused().then((next) => {
        if (!gone) setPaused(next);
      });
    };
    void clips.listen(read).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    read();
    return () => {
      gone = true;
      stop?.();
    };
  }, [clips]);
  return children({ text: paused === null ? null : paused ? "paused" : "keeps what you copy" });
}

/** The core goes on with it for as long as the widget is there. */
const always =
  (text: string) =>
  ({ children }: LiveProps) =>
    children({ text });

const LIVE: Partial<Record<WidgetKind, (props: LiveProps) => ReactNode>> = {
  timer: TimerLive,
  stopwatch: StopwatchLive,
  focus: FocusLive,
  alarm: AlarmLive,
  keepAwake: KeepAwakeLive,
  warmScreen: WarmLive,
  breakReminder: BreakLive,
  standUp: ({ children }) => children({ text: every(STAND_EVERY) }),
  eyeRest: ({ children }) => children({ text: every(EYES_EVERY) }),
  water: WaterLive,
  sleepTimer: SleepLive,
  doNotDisturb: QuietLive,
  clipboardHistory: ClipsLive,
  recentlyPlayed: always("notes what you play"),
  sessionTimer: always("counts game time"),
  gameLibrary: always("counts game time"),
  screenTime: always("counts app time"),
  quickLauncher: always("notes which apps you use"),
  exportProgress: always("watches for exports"),
  liveTimer: always("counts your streams"),
};

const Still = ({ children }: LiveProps) => children({ text: null });

/** Whether a widget of `kind` can go on doing something while it isn't drawn. */
export const goesOn = (kind: WidgetKind) => kind in LIVE;

/** Gives its child what waiting widget `id` does now, as it changes. */
export function LiveState({ kind, ...props }: LiveProps & { kind: WidgetKind }) {
  const Of = LIVE[kind] ?? Still;
  return <Of {...props} />;
}
