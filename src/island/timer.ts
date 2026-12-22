import {
  isFocusKey,
  keyOf,
  left,
  length,
  load,
  pause,
  ROUNDS,
  running,
  save,
  settle,
  start,
  type Focus,
} from "../widgets/focus";
import {
  DONE_MS,
  loadQuick,
  QUICK_KEY,
  quickAddMinute,
  quickDone,
  quickLeft,
  quickPause,
  quickResume,
  quickRunning,
  quickStart,
  saveQuick,
} from "./quickTimer";

// The timers the Island shows and acts on (Figma Level=Hover, State=Timer
// 728:113282: +1 min and pause): each Focus widget's timer, kept in the
// page's storage (src/widgets/focus.ts), and the Island's own quick timer
// (quickTimer.ts). The widget and its dock tile hear a change made here as
// a storage event.

/** One timer as the Island shows it. */
export interface IslandTimer {
  /** "focus:4" for Focus widget 4's, "quick" for the Island's own. */
  key: string;
  /** Time left now, in ms. */
  left: number;
  running: boolean;
  /** "of 25 min, round 2", "of 10 min". */
  caption: string;
}

/** "of 25 min, round 2" (Figma 728:113182); a break says which. */
export function timerCaption(focus: Focus): string {
  const minutes = String(Math.round(length(focus.phase, focus.round) / 60_000));
  if (focus.phase === "focus")
    return `of ${minutes} min, round ${String(focus.round)}`;
  return focus.round >= ROUNDS
    ? `of ${minutes} min, long break`
    : `of ${minutes} min, break`;
}

/** Whether a storage key is a timer's: a change to it is read again. */
export function isTimerKey(key: string | null): boolean {
  return key === QUICK_KEY || isFocusKey(key);
}

/** The widget a storage key belongs to, or null for another key. */
function idOf(key: string): number | null {
  if (!isFocusKey(key)) return null;
  const id = Number(key.slice(keyOf(0).length - 1));
  return Number.isInteger(id) && keyOf(id) === key ? id : null;
}

/** The Focus widget a timer's key names, or null for the quick timer. */
function focusId(key: string): number | null {
  const id = key.startsWith("focus:") ? Number(key.slice(6)) : NaN;
  return Number.isInteger(id) ? id : null;
}

function focusView(id: number, focus: Focus, now: number): IslandTimer {
  return {
    key: `focus:${String(id)}`,
    left: left(focus, now),
    running: running(focus),
    caption: timerCaption(focus),
  };
}

/** Every timer there is, settled to `now`: the Focus widgets' and the quick one. */
function stored(now: number): IslandTimer[] {
  const found: IslandTimer[] = [];
  try {
    for (let at = 0; at < window.localStorage.length; at += 1) {
      const key = window.localStorage.key(at);
      const id = key === null ? null : idOf(key);
      if (id === null || window.localStorage.getItem(keyOf(id)) === null) continue;
      found.push(focusView(id, settle(load(id, now), now), now));
    }
  } catch {
    // Storage off: no timer to show.
  }
  const quick = loadQuick(now);
  // One that has ended is "Timer done", not a timer.
  if (quick && !quickDone(quick, now)) {
    found.push({
      key: "quick",
      left: quickLeft(quick, now),
      running: quickRunning(quick),
      caption: `of ${String(quick.minutes)} min`,
    });
  }
  return found;
}

/** The timer that runs at `now`: the one that ends first. */
export function runningEntry(now: number): IslandTimer | null {
  return stored(now)
    .filter((each) => each.running)
    .reduce<IslandTimer | null>(
      (best, each) => (best === null || each.left < best.left ? each : best),
      null,
    );
}

/** The timer `key` names at `now`, or null when it is gone. */
export function entry(key: string, now: number): IslandTimer | null {
  return stored(now).find((each) => each.key === key) ?? null;
}

/** One more minute on the timer `key` names. */
export function addMinute(key: string, now: number): void {
  const id = focusId(key);
  if (id !== null) {
    if (window.localStorage.getItem(keyOf(id)) === null) return;
    const focus = settle(load(id, now), now);
    save(id, { ...focus, left: focus.left + 60_000 });
    return;
  }
  const quick = loadQuick(now);
  if (quick && !quickDone(quick, now)) saveQuick(quickAddMinute(quick));
}

/** Pauses the timer `key` names, or starts it again. */
export function toggleTimer(key: string, now: number): void {
  const id = focusId(key);
  if (id !== null) {
    if (window.localStorage.getItem(keyOf(id)) === null) return;
    const focus = settle(load(id, now), now);
    save(id, running(focus) ? pause(focus, now) : start(focus, now));
    return;
  }
  const quick = loadQuick(now);
  if (!quick || quickDone(quick, now)) return;
  saveQuick(quickRunning(quick) ? quickPause(quick, now) : quickResume(quick, now));
}

/** Starts the quick timer at `minutes`, in place of any before. */
export function startQuick(minutes: number, now: number): void {
  saveQuick(quickStart(minutes, now));
}

/** The quick timer that has just ended ("Timer done"): its length in minutes, or null. */
export function doneMinutes(now: number): number | null {
  const quick = loadQuick(now);
  return quick && quickDone(quick, now) ? quick.minutes : null;
}

/** When "Timer done" stops showing by itself (ms since 1970), or null when it doesn't show. */
export function doneUntil(now: number): number | null {
  const quick = loadQuick(now);
  if (quick?.since == null || !quickDone(quick, now)) return null;
  return quick.since + quick.left + DONE_MS;
}

/** When the quick timer ends, if it runs: the moment "Timer done" starts. */
export function quickEndsAt(now: number): number | null {
  const quick = loadQuick(now);
  return quick?.since == null ? null : quick.since + quick.left;
}

/** Dismiss: forgets the quick timer that ended. */
export function dismissDone(): void {
  saveQuick(null);
}
