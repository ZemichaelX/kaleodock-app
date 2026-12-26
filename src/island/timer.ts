import {
  isFocusKey,
  left,
  length,
  ROUNDS,
  running,
  runningEntry as runningFocusEntry,
  wholeOf,
  type Focus,
} from "../widgets/focus";
import type { SessionEnded } from "../notifications/types";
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
import { lengthText } from "./length";

// The timers the Island shows and acts on (Figma Level=Hover, State=Timer
// 728:113282: +1 min and pause, and End, KD-450): each Focus widget's timer, and the
// Island's own quick timer (quickTimer.ts).
//
// The Focus timers are lane 2's (src/widgets/focus.ts), and so is their
// storage: the Island never reads or writes it itself. What it needs comes
// in as `FocusTimers`, through `IslandControls.timers`: lane 2's own typed
// functions, handed over by the app (asked of lane 2 in
// docs/island-hover.md). Without them the Island shows the running Focus
// timer through lane 2's `runningEntry`, and cannot act on it. Either way
// the timer is named by its widget ("focus:4"), the one name its end is
// told under, by the Island and by the widget alike (KD-051). The quick
// timer is the Island's own and needs nothing.

/** One Focus widget's timer, as lane 2 gives it. */
export interface FocusEntry {
  /** The Focus widget it belongs to. */
  id: number;
  focus: Focus;
}

/** The Focus timers, read and acted on. Lane 2 provides these. */
export interface FocusTimers {
  /** The timer that runs at `now` (the one that ends first), or null. */
  runningEntry: (now: number) => FocusEntry | null;
  /** Widget `id`'s timer at `now`, running or paused, or null when it is gone. */
  entry: (id: number, now: number) => FocusEntry | null;
  /** One more minute on widget `id`'s timer. */
  addMinute: (id: number, now: number) => void;
  /** Pauses widget `id`'s timer, or starts it again. */
  toggle: (id: number, now: number) => void;
  /** Ends widget `id`'s session: a first round that waits for Start. */
  end: (id: number, now: number) => void;
}

/** One timer as the Island shows it. */
export interface IslandTimer {
  /** "focus:4" for Focus widget 4's, "quick" for the Island's own. */
  key: string;
  /** Time left now, in ms. */
  left: number;
  running: boolean;
  /** "of 25 min, round 2", "of 10 min". */
  caption: string;
  /** What it is: the quick timer, a Focus round or a break. */
  kind: SessionEnded["kind"];
  /** When it runs out (ms since 1970); null while paused. */
  endsAt: number | null;
  /** How long it runs for, in minutes, with any minutes added. */
  minutes: number;
}

/**
 * The timer that ran out between two looks: `was` ran, its time is up at
 * `now`, and what runs now is not it. A timer that was paused, skipped,
 * reset or given more time has not run out: its end is not behind `now`,
 * or it is still the one running.
 */
export function endedSession(was: IslandTimer | null, running: IslandTimer | null, now: number): SessionEnded | null {
  if (was?.endsAt == null || was.endsAt > now) return null;
  if (running?.key === was.key && running.kind === was.kind && running.endsAt === was.endsAt) return null;
  return { kind: was.kind, key: was.key, minutes: was.minutes, endedAt: was.endsAt };
}

/** "of 25 min, round 2" (Figma 728:113182); a break says which. */
export function timerCaption(focus: Focus): string {
  const whole = lengthText(length(focus.phase, focus.round) / 60_000);
  if (focus.phase === "focus")
    return `of ${whole}, round ${String(focus.round)}`;
  return focus.round >= ROUNDS
    ? `of ${whole}, long break`
    : `of ${whole}, break`;
}

/** Whether a storage key is a timer's: a change to it is read again. */
export function isTimerKey(key: string | null): boolean {
  return key === QUICK_KEY || isFocusKey(key);
}

/**
 * The name of Focus widget `id`'s timer: what the Island shows it under,
 * and what its end is told under. The Focus widget tells the same end by
 * the same name, so the core posts one toast for it.
 */
export function focusKey(id: number): string {
  return `focus:${String(id)}`;
}

/** The Focus widget a timer's key names, or null for another timer. */
function focusId(key: string): number | null {
  const id = key.startsWith("focus:") ? Number(key.slice(6)) : NaN;
  return Number.isInteger(id) ? id : null;
}

function focusView(key: string, focus: Focus, now: number): IslandTimer {
  return {
    key,
    left: left(focus, now),
    running: running(focus),
    caption: timerCaption(focus),
    kind: focus.phase,
    endsAt: focus.since === null ? null : focus.since + focus.left,
    minutes: Math.max(1, Math.round(wholeOf(focus) / 60_000)),
  };
}

/** The running Focus timer, named by its widget: from the timers when they are given, else from lane 2's own read. */
function runningFocus(timers: FocusTimers | undefined, now: number): IslandTimer | null {
  const found = timers ? timers.runningEntry(now) : runningFocusEntry(now);
  return found ? focusView(focusKey(found.id), found.focus, now) : null;
}

/** The quick timer, unless it has ended: one that has is "Timer done", not a timer. */
function quickView(now: number): IslandTimer | null {
  const quick = loadQuick(now);
  if (!quick || quickDone(quick, now)) return null;
  return {
    key: "quick",
    left: quickLeft(quick, now),
    running: quickRunning(quick),
    caption: `of ${lengthText(quick.minutes)}`,
    kind: "timer",
    endsAt: quick.since === null ? null : quick.since + quick.left,
    minutes: quick.minutes,
  };
}

/** The timer that runs at `now`: the one that ends first. */
export function runningEntry(timers: FocusTimers | undefined, now: number): IslandTimer | null {
  const quick = quickView(now);
  return [runningFocus(timers, now), quick?.running ? quick : null].reduce<IslandTimer | null>(
    (best, each) => (each !== null && (best === null || each.left < best.left) ? each : best),
    null,
  );
}

/** The timer `key` names at `now`, running or paused, or null when it is gone or cannot be read. */
export function entry(
  timers: FocusTimers | undefined,
  key: string,
  now: number,
): IslandTimer | null {
  if (key === "quick") return quickView(now);
  const id = focusId(key);
  const found = id === null ? null : (timers?.entry(id, now) ?? null);
  return found ? focusView(key, found.focus, now) : null;
}

/** Whether the timer `key` names can be acted on: the quick timer always, a Focus timer with lane 2's timers. */
export function canAct(timers: FocusTimers | undefined, key: string | null): boolean {
  if (key === null) return false;
  return key === "quick" || (timers !== undefined && focusId(key) !== null);
}

/** One more minute on the timer `key` names. */
export function addMinute(timers: FocusTimers | undefined, key: string, now: number): void {
  const id = focusId(key);
  if (id !== null) {
    timers?.addMinute(id, now);
    return;
  }
  if (key !== "quick") return;
  const quick = loadQuick(now);
  if (quick && !quickDone(quick, now)) saveQuick(quickAddMinute(quick));
}

/** Pauses the timer `key` names, or starts it again. */
export function toggleTimer(timers: FocusTimers | undefined, key: string, now: number): void {
  const id = focusId(key);
  if (id !== null) {
    timers?.toggle(id, now);
    return;
  }
  if (key !== "quick") return;
  const quick = loadQuick(now);
  if (!quick || quickDone(quick, now)) return;
  saveQuick(quickRunning(quick) ? quickPause(quick, now) : quickResume(quick, now));
}

/** Ends the timer `key` names before its time: no toast, nothing left to resume. */
export function endTimer(timers: FocusTimers | undefined, key: string, now: number): void {
  const id = focusId(key);
  if (id !== null) timers?.end(id, now);
  else if (key === "quick") saveQuick(null);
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
