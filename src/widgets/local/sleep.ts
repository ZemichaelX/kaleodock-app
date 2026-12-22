// The sleep timer, as the widget and its tile start, stop and name it.
import type { NowPlayingView } from "../../ipc/bindings";
import { useReading } from "../useReading";
import type { LocalCore, Sleep } from "./core";
import type { Store } from "./store";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { useAsked } from "./useAsked";

const nothing = () => Promise.resolve(null);
const same = () => null;
const MINUTE = 60_000;
const OFF: Sleep = { on: null, minutes: null, fade: true, keptOn: null };

/** What the next timer starts with: the last one's. */
interface Choice {
  minutes: number;
  fade: boolean;
}

/** One timer, so one entry for every widget. */
export const sleepStore: Store<Choice> = {
  prefix: "kd.sleep",
  fresh: () => ({ minutes: 30, fade: true }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { minutes, fade } = value as Partial<Record<keyof Choice, unknown>>;
    return typeof minutes === "number" && minutes >= 1 && minutes <= 720 && typeof fade === "boolean" ? { minutes, fade } : null;
  },
};

export interface SleepTimer {
  sleep: Sleep;
  now: number;
  /** What a press on the ring starts, in minutes. */
  minutes: number;
  fade: boolean;
  /** `null` for the end of the track. */
  start: (minutes: number | null) => void;
  stop: () => void;
  setFade: (fade: boolean) => void;
}

/** When the track that plays ends; null when nothing plays, or the app doesn't say. */
export const trackEnd = (view: NowPlayingView | null): number | null =>
  view?.playing && view.durationMs !== null && view.durationMs > 0 && view.sampledMs !== null ? view.sampledMs + view.durationMs - (view.positionMs ?? 0) : null;

export function useSleep(core: Pick<LocalCore, "readSleep" | "startSleep" | "stopSleep" | "fadeSleep">, ends: number | null, fixed: Sleep | undefined, fixedNow: number | undefined): SleepTimer {
  const [view, ask] = useAsked(useReading(core.readSleep ?? nothing, null, same, fixed));
  const [choice, choose] = useStore(sleepStore, 0, undefined);
  const saved = view ?? OFF;
  // The last minute counts in seconds.
  const now = useTick((at) => (saved.on === null ? null : saved.on.to - at < MINUTE ? "second" : "minute"), fixedNow);
  // Over since the last reading.
  const sleep = saved.on !== null && saved.on.to <= now ? OFF : saved;
  const fade = sleep.on === null ? choice.fade : sleep.fade;
  return {
    sleep,
    now,
    minutes: choice.minutes,
    fade,
    start: (minutes) => {
      const from = Date.now();
      const to = minutes === null ? ends : from + minutes * MINUTE;
      if (to === null) return;
      if (minutes !== null) choose((was) => ({ ...was, minutes }));
      core.startSleep?.(minutes, choice.fade);
      ask({ on: { from, to }, minutes, fade: choice.fade, keptOn: null });
    },
    stop: () => {
      core.stopSleep?.();
      ask({ ...OFF });
    },
    setFade: (on) => {
      choose((was) => ({ ...was, fade: on }));
      core.fadeSleep?.(on);
      if (sleep.on !== null) ask({ ...sleep, fade: on });
    },
  };
}

/** What is left: whole minutes as the clock counts them, so that they fit the time it ends; seconds in the last one. */
export function leftOf(to: number, now: number): { count: number; unit: "min" | "sec" } {
  if (to - now < MINUTE) return { count: Math.max(0, Math.ceil((to - now) / 1000)), unit: "sec" };
  return { count: Math.max(1, Math.floor(to / MINUTE) - Math.floor(now / MINUTE)), unit: "min" };
}

export const lengthText = (minutes: number): string => (minutes % 60 === 0 ? `${String(minutes / 60)} h` : `${String(minutes)} min`);
