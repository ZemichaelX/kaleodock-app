// Small words the online widgets share: how long ago, how long it took,
// and what is wrong when a reading didn't come.
import type { Reading } from "./core";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

export const plural = (count: number, one: string): string => (count === 1 ? one : `${one}s`);

/** "3 min", "2 h", "4 d"; "under 1 min" for less. */
export function age(ms: number): string {
  if (ms < MINUTE) return "under 1 min";
  if (ms < HOUR) return `${String(Math.floor(ms / MINUTE))} min`;
  if (ms < 2 * DAY) return `${String(Math.floor(ms / HOUR))} h`;
  return `${String(Math.floor(ms / DAY))} d`;
}

/** "3 min ago", or "just now". */
export function ago(then: number, now: number): string {
  return now - then < MINUTE ? "just now" : `${age(now - then)} ago`;
}

/** "48s", "2m 10s", "1h 04m". */
export function took(seconds: number): string {
  const two = (value: number) => String(value).padStart(2, "0");
  if (seconds < 60) return `${String(seconds)}s`;
  if (seconds < 3600) return `${String(Math.floor(seconds / 60))}m ${two(seconds % 60)}s`;
  return `${String(Math.floor(seconds / 3600))}h ${two(Math.floor(seconds / 60) % 60)}m`;
}

/**
 * What a widget says beside an old reading, or null while it is fresh:
 * "Offline, 2 h old". Short enough for S.
 */
export function stale(reading: Reading<unknown>, now: number): string | null {
  const old = `${age(now - (reading.updatedMs ?? 0))} old`;
  switch (reading.health) {
    case "offline":
      return `Offline, ${old}`;
    case "limited":
      return `On hold, ${old}`;
    case "refused":
      return `No answer, ${old}`;
    case "missing":
      return `No access, ${old}`;
    default:
      return null;
  }
}

/** What a widget says instead of a reading it has never had. */
export function missing(name: string, reading: Reading<unknown> | null): string {
  switch (reading?.health) {
    case "offline":
      return `${name} not reached. Trying again soon.`;
    case "limited":
      return `${name} asked us to slow down. Trying again later.`;
    case "refused":
      return `${name} had a problem. Trying again soon.`;
    case "missing":
      return `Gone from ${name}, or this sign-in can't see it.`;
    default:
      return `Reading ${name}`;
  }
}
