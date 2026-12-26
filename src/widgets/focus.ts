// The Focus timer's state (Figma 63:948): rounds of focus and break. Times
// are Date.now() milliseconds, so the timer keeps going while the page is
// hidden and across a restart of the dock (kept in the page's storage, per
// widget). A break starts on its own when a focus round ends; the next
// focus round waits for Start.

import { lengthText } from "../island/length";
import { TAKEN_OUT, pruneSaved, put, takenOut } from "./local/saved";

export type Phase = "focus" | "break";

export const ROUNDS = 4;
export const FOCUS_MS = 25 * 60_000;
export const BREAK_MS = 5 * 60_000;
/** After the last round. */
export const LONG_BREAK_MS = 15 * 60_000;

const MINUTE = 60_000;

export interface Focus {
  phase: Phase;
  /** 1 to ROUNDS: the round this focus or break belongs to. */
  round: number;
  /** When it was last started; null while paused. */
  since: number | null;
  /** Time left at `since`, or now while paused. */
  left: number;
  /** Focus time counted on `day` (YYYY-MM-DD), not counting the run since `since`. */
  day: string;
  today: number;
}

export function dayKey(ms: number): string {
  const date = new Date(ms);
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${String(date.getFullYear())}-${month}-${day}`;
}

export function fresh(now: number): Focus {
  return {
    phase: "focus",
    round: 1,
    since: null,
    left: FOCUS_MS,
    day: dayKey(now),
    today: 0,
  };
}

export function length(phase: Phase, round: number): number {
  if (phase === "focus") return FOCUS_MS;
  return round >= ROUNDS ? LONG_BREAK_MS : BREAK_MS;
}

/** What the time left counts from: the phase's length, or more once minutes were added (`addMinute`). */
export function wholeOf({ phase, round, left: rest }: Focus): number {
  return Math.max(length(phase, round), Math.ceil(rest / MINUTE) * MINUTE);
}

export function running(focus: Focus): boolean {
  return focus.since !== null;
}

/** Time left at `now`. */
export function left(focus: Focus, now: number): number {
  return focus.since === null
    ? focus.left
    : Math.max(0, focus.left - (now - focus.since));
}

/** Not started: a whole phase left and paused. */
export function ready(focus: Focus): boolean {
  return (
    focus.since === null && focus.left === length(focus.phase, focus.round)
  );
}

/** Adds focus time run up to `until` to its day's total. */
function bank(focus: Focus, until: number): Focus {
  if (focus.since === null || focus.phase !== "focus") return focus;
  const ran = Math.max(0, Math.min(until - focus.since, focus.left));
  const day = dayKey(until);
  const today = day === focus.day ? focus.today + ran : ran;
  return { ...focus, day, today };
}

/** The phase after this one, from `at`, by the rule in this file's header. */
function next(focus: Focus, at: number, run: boolean): Focus {
  if (focus.phase === "focus") {
    const brk = length("break", focus.round);
    return { ...focus, phase: "break", since: run ? at : null, left: brk };
  }
  const round = focus.round >= ROUNDS ? 1 : focus.round + 1;
  return { ...focus, phase: "focus", round, since: null, left: FOCUS_MS };
}

/** Moves on past every phase that has ended by `now`. */
export function settle(focus: Focus, now: number): Focus {
  let state = focus;
  // At most a focus and its break end before a round waits for Start.
  for (
    let step = 0;
    step < 3 && state.since !== null && state.since + state.left <= now;
    step += 1
  ) {
    const end = state.since + state.left;
    state = next(bank(state, end), end, true);
  }
  return state;
}

/** A phase that runs out by itself: what, how long it ran for, and when. */
export interface PhaseEnd {
  phase: Phase;
  minutes: number;
  at: number;
}

/**
 * The ends that lie ahead of a timer left alone: a focus round's and its
 * break's, or a break's. None while it is paused.
 */
export function endsOf(focus: Focus): PhaseEnd[] {
  const ends: PhaseEnd[] = [];
  let state = focus;
  while (state.since !== null) {
    const at = state.since + state.left;
    ends.push({ phase: state.phase, minutes: Math.max(1, Math.round(wholeOf(state) / MINUTE)), at });
    state = next(state, at, true);
  }
  return ends;
}

export function start(focus: Focus, now: number): Focus {
  const state = settle(focus, now);
  return running(state) ? state : { ...state, since: now };
}

export function pause(focus: Focus, now: number): Focus {
  const state = settle(focus, now);
  if (!running(state)) return state;
  return { ...bank(state, now), since: null, left: left(state, now) };
}

/** Ends the session: back to a first round that waits for Start. The time run counts for today. */
export function stop(focus: Focus, now: number): Focus {
  const { day, today } = bank(settle(focus, now), now);
  return { ...fresh(now), day, today };
}

/** Ends this phase now, as if its time were up; a paused timer stays paused. */
export function skip(focus: Focus, now: number): Focus {
  const state = settle(focus, now);
  const was = running(state);
  const banked = bank(state, now);
  return next(banked, now, was);
}

/** Switches to a whole focus or break, paused (L's tabs). */
export function choose(focus: Focus, phase: Phase, now: number): Focus {
  const state = settle(focus, now);
  if (state.phase === phase) return state;
  const banked = bank(state, now);
  return { ...banked, phase, since: null, left: length(phase, state.round) };
}

/** Focus time on the day of `now`, the running round included. */
export function todayMs(focus: Focus, now: number): number {
  const counted = focus.day === dayKey(now) ? focus.today : 0;
  if (focus.since === null || focus.phase !== "focus") return counted;
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  const from = Math.max(focus.since, midnight);
  return counted + Math.max(0, Math.min(now, focus.since + focus.left) - from);
}

/** "18:24": minutes and seconds left, rounded up so 0:00 means done. */
export function minutesSeconds(ms: number): string {
  const total = Math.ceil(Math.max(0, ms) / 1000);
  return `${String(Math.floor(total / 60))}:${String(total % 60).padStart(2, "0")}`;
}

/** "1h 15m", "25 min": whole minutes gone by. */
export function hoursMinutes(ms: number): string {
  return lengthText(Math.floor(Math.max(0, ms) / 60_000));
}

const KEY = "kaleo.focus.";

/** Where widget `id`'s timer is kept. The dock's tile of a pinned widget shares it, and each hears the other's changes (a storage event). */
export function keyOf(id: number): string {
  return KEY + String(id);
}

function valid(value: unknown): value is Focus {
  if (typeof value !== "object" || value === null) return false;
  const focus = value as Record<string, unknown>;
  return (
    (focus.phase === "focus" || focus.phase === "break") &&
    typeof focus.round === "number" &&
    focus.round >= 1 &&
    focus.round <= ROUNDS &&
    (focus.since === null || typeof focus.since === "number") &&
    typeof focus.left === "number" &&
    typeof focus.day === "string" &&
    typeof focus.today === "number"
  );
}

export function load(id: number, now: number): Focus {
  try {
    const parsed: unknown = JSON.parse(
      window.localStorage.getItem(keyOf(id)) ?? "null",
    );
    return valid(parsed) ? parsed : fresh(now);
  } catch {
    return fresh(now);
  }
}

/** Whether a storage key is a Focus timer's, or says which of them no widget has now. */
export function isFocusKey(key: string | null): boolean {
  return key === TAKEN_OUT || (key?.startsWith(KEY) ?? false);
}

/** One Focus widget's timer. */
export interface FocusEntry {
  /** The widget's id. */
  id: number;
  focus: Focus;
}

/** The numbers of the Focus widgets that keep a timer and weren't taken out. */
export function focusWidgets(): number[] {
  const gone = takenOut();
  return Object.keys(window.localStorage)
    .filter((key) => key.startsWith(KEY))
    .map((key) => Number(key.slice(KEY.length)))
    .filter((id) => Number.isInteger(id) && !gone.has(id));
}

/** The timers kept for widgets on the desktop or in the dock, settled to `now`. */
function stored(now: number): FocusEntry[] {
  const found: FocusEntry[] = [];
  try {
    for (const id of focusWidgets()) {
      const parsed: unknown = JSON.parse(window.localStorage.getItem(keyOf(id)) ?? "null");
      if (valid(parsed)) found.push({ id, focus: settle(parsed, now) });
    }
  } catch {
    // Storage off or a bad value: no more timers to show.
  }
  return found;
}

/**
 * The Focus timer that runs at `now`, of every widget's (the Island shows
 * it): the one that ends first; null when none runs.
 */
export function runningEntry(now: number): FocusEntry | null {
  return stored(now)
    .filter(({ focus }) => running(focus))
    .reduce<FocusEntry | null>((first, one) => (first && left(first.focus, now) <= left(one.focus, now) ? first : one), null);
}

export function runningTimer(now: number): Focus | null {
  return runningEntry(now)?.focus ?? null;
}

/** Widget `id`'s timer, running or paused; null when it has none. */
export function entry(id: number, now: number): FocusEntry | null {
  return stored(now).find((one) => one.id === id) ?? null;
}

/** One more minute on widget `id`'s timer. The widget and its tile hear it, as they do every save. */
export function addMinute(id: number, now: number): void {
  const found = entry(id, now);
  if (found) save(id, { ...found.focus, left: found.focus.left + MINUTE });
}

/** Pauses widget `id`'s timer if it runs, else starts it. */
export function toggle(id: number, now: number): void {
  const found = entry(id, now);
  if (found) save(id, running(found.focus) ? pause(found.focus, now) : start(found.focus, now));
}

/** Ends widget `id`'s session (`stop`). */
export function end(id: number, now: number): void {
  const found = entry(id, now);
  if (found) save(id, stop(found.focus, now));
}

export function save(id: number, focus: Focus): void {
  put(keyOf(id), JSON.stringify(focus));
}

/** Forgets the timers of widgets that are gone, so a new widget given an old id starts fresh. */
export function prune(ids: readonly number[]): void {
  pruneSaved(KEY, ids);
}
