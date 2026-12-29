import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";
import type { OnlineHealth } from "../../ipc/bindings";
import type { MeetingsCore } from "./AgendaFrame";
import type { NetlifyCore, VercelCore } from "./deploys";
import type { FeedsCore } from "./feeds";
import type { GithubCore } from "./github";
import type { HistoryCore } from "./history";
import type { LatencyCore } from "./latency";
import type { MoneyCore } from "./money";
import type { ObsCore } from "./obs";
import type { OnlineKind } from "./kinds";
import { onClockMoved } from "../useMinute";
import type { WeatherCore } from "../useWeather";

/** The online widgets' way to the core: one part for each service. */
export interface OnlineCore {
  github: GithubCore;
  obs: ObsCore;
  money: MoneyCore;
  feeds: FeedsCore;
  meetings: MeetingsCore;
  history: HistoryCore;
  latency: LatencyCore;
  weather: WeatherCore;
  vercel: VercelCore;
  netlify: NetlifyCore;
  /** The widgets window takes the keyboard, so a field gets the typing. */
  takeKeyboard: () => void;
  /** What the library's previews have picked (sample.ts); never set on the desktop or in the dock. */
  picked?: Partial<Record<OnlineKind, unknown>>;
}

/**
 * A reading from the core (src-tauri/src/online/mod.rs `OnlineReading`).
 * Times are ms since 1970, 0 for never; bindings give an f64 as nullable.
 */
export interface Reading<T> {
  /** The last one that came through, however old. */
  value: T | null;
  updatedMs: number | null;
  health: OnlineHealth;
  /** Asking again before this gives the same. */
  nextMs: number | null;
  /** This PC's clock is wrong, by what a service said. */
  clockWrong?: boolean;
}

/** The core says when to ask again; never sooner than this, or later than that. */
const SOONEST = 5_000;
const LATEST = 60 * 60_000;

/**
 * A reading from the core, asked for again when the core says it is due
 * and only while the page can be seen. Widgets that ask the same share one
 * request in the core. `read` is null while there is nothing to ask (not
 * signed in, say); `read` and `backOnline` must be the same functions from
 * one render to the next, or the asking starts over. `soonest` is for a
 * service on this PC, which may be asked more often.
 */
export function useOnline<T>(
  read: (() => Promise<Reading<T>>) | null,
  backOnline: () => Promise<unknown>,
  soonest = SOONEST,
): Reading<T> | null {
  const [got, setGot] = useState<{ read: () => Promise<Reading<T>>; reading: Reading<T> } | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (!read) return undefined;
    let live = true;
    let busy = false;
    let timer: number | undefined;
    const go = () => {
      window.clearTimeout(timer);
      if (busy || !live || document.visibilityState !== "visible") return;
      busy = true;
      void waits(read())
        .catch(() => null)
        .then((reading) => {
          busy = false;
          if (!live) return;
          if (reading) setGot({ read, reading });
          const wait = (reading?.nextMs ?? 0) - Date.now();
          timer = window.setTimeout(go, Math.min(LATEST, Math.max(soonest, wait)));
        });
    };
    // Windows is back on the network: no need to sit out the wait.
    const online = () => {
      void backOnline().then(go);
    };
    go();
    document.addEventListener("visibilitychange", go);
    window.addEventListener("online", online);
    // The clock was put right, or the PC slept: what was due may be long gone.
    const deaf = onClockMoved(go);
    return () => {
      live = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", go);
      window.removeEventListener("online", online);
      deaf();
    };
  }, [read, backOnline, soonest, waits]);
  return got !== null && got.read === read ? got.reading : null;
}
