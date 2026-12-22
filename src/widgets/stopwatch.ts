// The Stopwatch widget's state (Figma 101:2352): what it has counted,
// whether it runs, and its laps. Times are Date.now() milliseconds, so a
// stopwatch keeps counting while the page is hidden and across a restart
// of the dock (the state is kept in the page's storage, per widget).

export interface Watch {
  /** When it was last started; null while stopped. */
  since: number | null;
  /** Time counted before `since`. */
  banked: number;
  /** Finished laps, oldest first, in milliseconds. */
  laps: number[];
}

export const ZERO: Watch = { since: null, banked: 0, laps: [] };

export function elapsed(watch: Watch, now: number): number {
  return watch.banked + (watch.since === null ? 0 : Math.max(0, now - watch.since));
}

export function running(watch: Watch): boolean {
  return watch.since !== null;
}

export function start(watch: Watch, now: number): Watch {
  return running(watch) ? watch : { ...watch, since: now };
}

export function pause(watch: Watch, now: number): Watch {
  return running(watch) ? { ...watch, since: null, banked: elapsed(watch, now) } : watch;
}

/** The lap that is being timed now. */
export function currentLap(watch: Watch, now: number): number {
  return elapsed(watch, now) - watch.laps.reduce((sum, lap) => sum + lap, 0);
}

/** Ends the current lap; only while it runs. */
export function lap(watch: Watch, now: number): Watch {
  return running(watch) ? { ...watch, laps: [...watch.laps, currentLap(watch, now)] } : watch;
}

/** The fastest and slowest laps, by index, once there are two to compare. */
export function marks(laps: readonly number[]): { fastest: number | null; slowest: number | null } {
  if (laps.length < 2) return { fastest: null, slowest: null };
  let fastest = 0;
  let slowest = 0;
  laps.forEach((ms, at) => {
    if (ms < (laps[fastest] ?? Infinity)) fastest = at;
    if (ms > (laps[slowest] ?? -Infinity)) slowest = at;
  });
  return { fastest, slowest };
}

/**
 * Which finished laps L lists, newest first: up to `room`, always with the
 * fastest and slowest, then the newest.
 */
export function shownLaps(laps: readonly number[], room: number): number[] {
  const { fastest, slowest } = marks(laps);
  const picked = new Set<number>();
  for (const at of [fastest, slowest]) if (at !== null && picked.size < room) picked.add(at);
  for (let at = laps.length - 1; at >= 0 && picked.size < room; at -= 1) picked.add(at);
  return [...picked].sort((a, b) => b - a);
}

function tenths(ms: number): { hours: number; minutes: number; seconds: number; tenth: number } {
  const all = Math.floor(Math.max(0, ms) / 100);
  return {
    hours: Math.floor(all / 36_000),
    minutes: Math.floor(all / 600) % 60,
    seconds: Math.floor(all / 10) % 60,
    tenth: all % 10,
  };
}

const two = (n: number) => String(n).padStart(2, "0");

/** The running time: "03:41.6", or "1:03:41.6" past an hour. */
export function formatTime(ms: number): string {
  const { hours, minutes, seconds, tenth } = tenths(ms);
  const rest = `${two(seconds)}.${String(tenth)}`;
  return hours > 0 ? `${String(hours)}:${two(minutes)}:${rest}` : `${two(minutes)}:${rest}`;
}

/** A lap: "0:58.4", or "1:02:05.0" past an hour. */
export function formatLap(ms: number): string {
  const { hours, minutes, seconds, tenth } = tenths(ms);
  const rest = `${two(seconds)}.${String(tenth)}`;
  return hours > 0 ? `${String(hours)}:${two(minutes)}:${rest}` : `${String(minutes)}:${rest}`;
}

const KEY = "kd.stopwatch.";

/** Where widget `id`'s stopwatch is kept. The dock's tile of a pinned widget shares it, and each hears the other's changes (a storage event). */
export function keyOf(id: number): string {
  return KEY + String(id);
}

function valid(value: unknown): value is Watch {
  if (typeof value !== "object" || value === null) return false;
  const watch = value as Record<string, unknown>;
  return (
    (watch.since === null || typeof watch.since === "number") &&
    typeof watch.banked === "number" &&
    Array.isArray(watch.laps) &&
    watch.laps.every((ms) => typeof ms === "number")
  );
}

/** The saved state of widget `id`, or zero. */
export function load(id: number): Watch {
  try {
    const parsed: unknown = JSON.parse(window.localStorage.getItem(keyOf(id)) ?? "null");
    return valid(parsed) ? parsed : ZERO;
  } catch {
    return ZERO;
  }
}

export function save(id: number, watch: Watch): void {
  try {
    if (watch.since === null && watch.banked === 0 && watch.laps.length === 0) {
      window.localStorage.removeItem(keyOf(id));
    } else {
      window.localStorage.setItem(keyOf(id), JSON.stringify(watch));
    }
  } catch {
    // Storage full or off: the stopwatch still works, unsaved.
  }
}

/** Forgets the stopwatches of widgets that are gone, so a new widget given an old id starts at zero. */
export function prune(ids: readonly number[]): void {
  try {
    const keep = new Set(ids.map((id) => KEY + String(id)));
    const gone: string[] = [];
    for (let at = 0; at < window.localStorage.length; at += 1) {
      const key = window.localStorage.key(at);
      if (key?.startsWith(KEY) && !keep.has(key)) gone.push(key);
    }
    for (const key of gone) window.localStorage.removeItem(key);
  } catch {
    // Nothing saved to forget.
  }
}
