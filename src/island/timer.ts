import {
  isFocusKey,
  keyOf,
  left,
  load,
  pause,
  running,
  save,
  settle,
  start,
  type Focus,
} from "../widgets/focus";

// The Focus timer as the Island's controls act on it (Figma Level=Hover,
// State=Timer 728:113282: +1 min and pause). The timers live in the
// page's storage, one per Focus widget (src/widgets/focus.ts); the widget
// and its dock tile hear a change made here as a storage event.

/** One widget's timer. */
export interface IslandTimer {
  /** The Focus widget it belongs to. */
  id: number;
  focus: Focus;
}

/** The widget a storage key belongs to, or null for another key. */
function idOf(key: string): number | null {
  if (!isFocusKey(key)) return null;
  const id = Number(key.slice(keyOf(0).length - 1));
  return Number.isInteger(id) && keyOf(id) === key ? id : null;
}

/** Every Focus timer in storage, settled to `now`. */
function stored(now: number): IslandTimer[] {
  const found: IslandTimer[] = [];
  try {
    for (let at = 0; at < window.localStorage.length; at += 1) {
      const key = window.localStorage.key(at);
      const id = key === null ? null : idOf(key);
      if (id === null || window.localStorage.getItem(keyOf(id)) === null) continue;
      found.push({ id, focus: settle(load(id, now), now) });
    }
  } catch {
    // Storage off: no timer to show.
  }
  return found;
}

/** The timer that runs at `now`: the one that ends first, as the widget's `runningTimer` picks it. */
export function runningEntry(now: number): IslandTimer | null {
  return stored(now)
    .filter((each) => running(each.focus))
    .reduce<IslandTimer | null>(
      (best, each) =>
        best === null || left(each.focus, now) < left(best.focus, now) ? each : best,
      null,
    );
}

/** Widget `id`'s timer at `now`, or null when it is gone. */
export function entry(id: number, now: number): IslandTimer | null {
  return stored(now).find((each) => each.id === id) ?? null;
}

const MINUTE = 60_000;

/** One more minute on widget `id`'s timer. */
export function addMinute(id: number, now: number): void {
  const found = entry(id, now);
  if (!found) return;
  save(id, { ...found.focus, left: found.focus.left + MINUTE });
}

/** Pauses widget `id`'s timer, or starts it again. */
export function toggleTimer(id: number, now: number): void {
  const found = entry(id, now);
  if (!found) return;
  save(id, running(found.focus) ? pause(found.focus, now) : start(found.focus, now));
}
