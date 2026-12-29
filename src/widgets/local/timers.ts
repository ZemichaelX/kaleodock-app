// The Timer widget's state (Figma 101:1806): kitchen timers that count
// down. Times are Date.now() milliseconds, so a timer keeps going while the
// page is hidden and across a restart of the dock.
import type { Store } from "./store";

export interface Timer {
  id: number;
  /** "Pasta", or empty for one started from Quick start. */
  name: string;
  /** What it counts down from. */
  length: number;
  /** When it was last started; null while stopped. */
  since: number | null;
  /** Time left at `since`, or now while stopped. */
  left: number;
}

/** Newest first; the first is the one the ring shows. */
export type Timers = readonly Timer[];

export const MINUTE = 60_000;
/** A timer is at most a day, less a second, so the ring's figure fits. */
export const LONGEST = 24 * 60 * MINUTE - 1000;
/** The timers one widget keeps: the ring's and the two rows L has room for. */
export const MOST = 3;

export function make(id: number, name: string, length: number): Timer {
  return { id, name, length, since: null, left: length };
}

export const timerStore: Store<Timers> = {
  prefix: "kd.timer",
  fresh: () => [make(1, "", 5 * MINUTE)],
  read: (value) => (Array.isArray(value) && value.length > 0 && value.every(valid) ? value.slice(0, MOST) : null),
};

function valid(value: unknown): value is Timer {
  if (typeof value !== "object" || value === null) return false;
  const timer = value as Record<string, unknown>;
  return (
    typeof timer.id === "number" &&
    typeof timer.name === "string" &&
    typeof timer.length === "number" &&
    timer.length > 0 &&
    (timer.since === null || typeof timer.since === "number") &&
    typeof timer.left === "number"
  );
}

export function left(timer: Timer, now: number): number {
  return timer.since === null ? timer.left : Math.max(0, timer.left - Math.max(0, now - timer.since));
}

/** Counting down now. One that has reached zero is done, not running. */
export function running(timer: Timer, now: number): boolean {
  return timer.since !== null && left(timer, now) > 0;
}

export function done(timer: Timer, now: number): boolean {
  return left(timer, now) === 0;
}

/** Not started: its whole length left. */
export function ready(timer: Timer): boolean {
  return timer.since === null && timer.left === timer.length;
}

/** Starts, pauses, or starts again from the top once it is done. */
export function press(timer: Timer, now: number): Timer {
  if (done(timer, now)) return { ...timer, since: now, left: timer.length };
  if (timer.since !== null) return { ...timer, since: null, left: left(timer, now) };
  return { ...timer, since: now };
}

export function reset(timer: Timer): Timer {
  return { ...timer, since: null, left: timer.length };
}

/** A minute more: on the time left, and on the length once there is more left than that. */
export function addMinute(timer: Timer, now: number): Timer {
  const more = Math.min(LONGEST, left(timer, now) + MINUTE);
  return {
    ...timer,
    since: timer.since === null ? null : now,
    left: more,
    length: Math.max(timer.length, more),
  };
}

export function change(timers: Timers, id: number, how: (timer: Timer) => Timer): Timers {
  return timers.map((timer) => (timer.id === id ? how(timer) : timer));
}

/**
 * A new timer, started, in the ring. The ones already counting stay, up to
 * `MOST`; one that is done or never started gives up its place.
 */
export function begin(timers: Timers, name: string, length: number, now: number): Timers {
  const id = Math.max(0, ...timers.map((timer) => timer.id)) + 1;
  const kept = timers.filter((timer) => !done(timer, now) && !ready(timer));
  return [{ ...make(id, name, Math.min(length, LONGEST)), since: now }, ...kept].slice(0, MOST);
}

/** Puts timer `id` in the ring. */
export function raise(timers: Timers, id: number): Timers {
  const picked = timers.find((timer) => timer.id === id);
  return picked ? [picked, ...timers.filter((timer) => timer !== picked)] : timers;
}

/** When each timer that is counting ends. One that has ended keeps its time, which the core passes over. */
export function endsOf(timers: Timers): number[] {
  return timers.flatMap((timer) => (timer.since === null ? [] : [timer.since + timer.left]));
}

const two = (value: number) => String(value).padStart(2, "0");

/** "12:30", or "1:02:05" past the hour. Rounded up, so it reads 0:00 only when it is done. */
export function clockOf(ms: number): string {
  const seconds = Math.ceil(Math.max(0, ms) / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor(seconds / 60) % 60;
  return hours > 0 ? `${String(hours)}:${two(minutes)}:${two(seconds % 60)}` : `${two(minutes)}:${two(seconds % 60)}`;
}

/** What a typed length means, in milliseconds: "20" is minutes, "1:30" is minutes and seconds, "1:00:00" has hours. */
export function parseLength(text: string): number | null {
  const parts = text.trim().split(":");
  if (parts.length > 3 || !parts.every((part) => /^\d{1,4}$/.test(part))) return null;
  const numbers = parts.map(Number);
  const [first = 0, second = 0, third = 0] = numbers;
  const seconds = numbers.length === 3 ? first * 3600 + second * 60 + third : first * 60 + second;
  const ms = seconds * 1000;
  return ms > 0 && ms <= LONGEST ? ms : null;
}
