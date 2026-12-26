// The Island steps aside for windows (KD-419): what the page hears and
// keeps for the rule in aside.ts.
import { useEffect, useState } from "react";

import {
  freed,
  heard,
  LEAVE_MS,
  nextTurn,
  NO_CALLS,
  NOTHING_HEARD,
  OPEN_WAY,
  shows,
  UNSAID_WAY,
  type Calls,
  type Heard,
  type IslandMode,
  type Shows,
  type Times,
  type Way,
} from "./aside";

/** How the page learns of the Island's place, and says that something lasting is live. */
export interface AsideCore {
  /** What the app knows of the Island's place, now and each time it changes. Missing: as it always was. */
  way?: {
    read: () => Promise<Way | null>;
    listen: (listener: (way: Way | null) => void) => Promise<() => void>;
  };
  /** Something lasting is live, shown or not (`true`), or nothing any more. */
  waits?: (waits: boolean) => Promise<void>;
  /**
   * The app keeps the time: it is told the next moment to look again (ms,
   * or null for none) and says when that has come. A hidden page's own
   * timers may be woken only once a minute. Missing: the page's own timer.
   */
  wake?: {
    at: (atMs: number | null) => Promise<void>;
    listen: (listener: () => void) => Promise<() => void>;
  };
}

/**
 * What the page had before it began counts as there, not as new: a song
 * that already plays when the page loads again (its process is recycled
 * now and then) has not started.
 */
export const SETTLING_MS = 2000;

/**
 * What the app says of the Island's place; until it has, not over anything
 * (`UNSAID_WAY`). An app that says nothing of it, or can't: as it always was.
 */
export function useWay(core: AsideCore, fixed?: Way): Way {
  const source = core.way;
  const [way, setWay] = useState<Way>(fixed ?? (source ? UNSAID_WAY : OPEN_WAY));
  useEffect(() => {
    if (fixed !== undefined || !source) return undefined;
    let live = true;
    let told = false;
    let unlisten: (() => void) | null = null;
    void source
      .listen((next) => {
        told = true;
        if (live && next) setWay(next);
      })
      .then((stop) => {
        if (live) unlisten = stop;
        else stop();
      });
    void source
      .read()
      .then((next) => {
        if (live && !told) setWay(next ?? OPEN_WAY);
      })
      .catch(() => {
        if (live && !told) setWay(OPEN_WAY);
      });
    return () => {
      live = false;
      unlisten?.();
    };
  }, [source, fixed]);
  return fixed ?? way;
}

/** `on`, and for `ms` after it has ended: brought by hand, the Island goes a moment after the hand has left. */
function useLinger(on: boolean, ms: number, still: boolean): boolean {
  const [kept, setKept] = useState({ on, lingers: false });
  // In the render that `on` ends, not after it: the Island must not close
  // for a frame and open again.
  const lingers = kept.on === on ? kept.lingers : !on && !still;
  if (kept.on !== on) setKept({ on, lingers });
  useEffect(() => {
    if (!lingers) return undefined;
    const timer = window.setTimeout(() => {
      setKept((was) => ({ ...was, lingers: false }));
    }, ms);
    return () => {
      window.clearTimeout(timer);
    };
  }, [lingers, ms]);
  return on || lingers;
}

/**
 * Which lasting states show now (aside.ts `shows`), and the setting.
 * `now` is what is heard and when things end; `hand`: the pointer or the
 * keyboard is on the Island, or its hover level or panel is open.
 * `onWake`: a moment that was waited for has come, by the app's clock;
 * the timers are read again then, so one that has ended is said at once.
 * `freeAt`: when the message that shows now is over, or null (aside.ts `heard`).
 * `fixedNow` (tests): the time, standing still, with nothing lingering.
 */
export function useAside(
  core: AsideCore,
  now: Heard & Times,
  hand: boolean,
  onWake: () => void,
  freeAt: number | null,
  fixedNow?: number,
  fixedWay?: Way,
): { shows: Shows; mode: IslandMode; way: Way } {
  const way = useWay(core, fixedWay);
  // The time is read when something is heard and at each moment the
  // answer may change, never while drawing: between those moments the
  // answer is the same for any time (aside.ts `nextTurn`).
  const [clock, setClock] = useState(() => {
    const at = fixedNow ?? Date.now();
    return { at, born: at };
  });
  const [kept, setKept] = useState<{ heard: Heard; calls: Calls }>({ heard: NOTHING_HEARD, calls: NO_CALLS });
  const { song, timer, quiet, timerEndsAt, eventStartsAt } = now;
  const { born } = clock;
  useEffect(() => {
    // The moment it was heard is read here, after the draw that brought
    // it, and kept from a task of its own (not a timer: a hidden page's
    // timers wait up to a second, and a song must be called at once).
    let live = true;
    queueMicrotask(() => {
      if (!live) return;
      const at = fixedNow ?? Date.now();
      // What the page finds as it begins was there before it: no call.
      const settling = fixedNow === undefined && at - born < SETTLING_MS;
      setKept((was) => {
        const same = was.heard.song === song && was.heard.timer === timer && was.heard.quiet === quiet;
        if (same) {
          const calls = freeAt === null ? freed(was.calls, at) : was.calls;
          return calls === was.calls ? was : { ...was, calls };
        }
        const next = { song, timer, quiet };
        return { heard: next, calls: settling ? was.calls : heard(was.calls, was.heard, next, at, freeAt) };
      });
      setClock((was) => (was.at === at ? was : { ...was, at }));
    });
    return () => {
      live = false;
    };
  }, [song, timer, quiet, freeAt, fixedNow, born]);

  // One look at each moment the answer may change, and none between.
  const { calls } = kept;
  const at = fixedNow ?? clock.at;
  const times: Times = { timerEndsAt, eventStartsAt };
  const turn = nextTurn(calls, times, at);
  const { wake } = core;
  useEffect(() => {
    if (!wake || fixedNow !== undefined) return undefined;
    let live = true;
    let unlisten: (() => void) | null = null;
    void wake
      .listen(() => {
        setClock((was) => ({ ...was, at: Date.now() }));
        onWake();
      })
      .then((stop) => {
        if (live) unlisten = stop;
        else stop();
      });
    return () => {
      live = false;
      unlisten?.();
    };
  }, [wake, fixedNow, onWake]);
  useEffect(() => {
    if (!wake || fixedNow !== undefined) return;
    // A little past the moment, so that it has come by any clock.
    void wake.at(turn === null ? null : turn + 20).catch(() => undefined);
  }, [wake, turn, fixedNow]);
  // The page's own timer too: it is on time while the page is visible, and
  // whichever comes first counts.
  useEffect(() => {
    if (turn === null || fixedNow !== undefined) return undefined;
    const timeout = window.setTimeout(
      () => {
        setClock((was) => ({ ...was, at: Math.max(Date.now(), turn) }));
      },
      Math.max(0, turn - Date.now()) + 5,
    );
    return () => {
      window.clearTimeout(timeout);
    };
  }, [turn, fixedNow]);

  const held = useLinger(hand || way.called, LEAVE_MS, fixedNow !== undefined);
  return { shows: shows(way, held, calls, times, at), mode: way.mode, way };
}
