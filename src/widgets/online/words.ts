// Small words the online widgets share: how long ago, how long it took,
// and what is wrong when a reading didn't come.
import type { Reading } from "./core";
import { lengthText } from "../../island/length";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

export const plural = (count: number, one: string): string => (count === 1 ? one : `${one}s`);

/** "3 min", "2h", "4d"; "under 1 min" for less. */
export function age(ms: number): string {
  if (ms < MINUTE) return "under 1 min";
  if (ms < HOUR) return `${String(Math.floor(ms / MINUTE))} min`;
  if (ms < 2 * DAY) return lengthText(Math.floor(ms / HOUR) * 60);
  return `${String(Math.floor(ms / DAY))}d`;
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

/** Past its time by this much, a reading that was fine is an old one: the PC slept, or the service is slow. */
const LATE = 5 * MINUTE;
/** `now` moves on once a minute, so a reading may be this much ahead of it. */
const AHEAD = 2 * MINUTE;

/**
 * Whether Windows has a network. With one, a service that wasn't reached
 * is what is silent, not the PC. (A dead router still counts as one.)
 */
const connected = () => navigator.onLine;

/** "2h old"; a reading from the future was made before the clock was put back. */
function oldness(reading: Reading<unknown>, now: number): string {
  const since = now - (reading.updatedMs ?? 0);
  return since < -AHEAD ? "old reading" : `${age(since)} old`;
}

/**
 * What a widget says beside an old reading, or null while it is fresh:
 * "Offline, 2h old". Short enough for S.
 */
export function stale(reading: Reading<unknown>, now: number): string | null {
  // Every age is counted by the PC's clock.
  if (reading.clockWrong) return "PC clock is wrong";
  const old = oldness(reading, now);
  switch (reading.health) {
    case "good": {
      const next = reading.nextMs ?? 0;
      return next > 0 && now > next + LATE ? `${old.charAt(0).toUpperCase()}${old.slice(1)}` : null;
    }
    case "offline":
      return `${connected() ? "No answer" : "Offline"}, ${old}`;
    case "limited":
      return `On hold, ${old}`;
    case "refused":
      return `No answer, ${old}`;
    case "changed":
      return `Update due, ${old}`;
    case "old":
      return `${old.charAt(0).toUpperCase()}${old.slice(1)}`;
    case "missing":
      return `No access, ${old}`;
    default:
      return null;
  }
}

/** A service's name in the middle of a sentence: "the ECB", "your feeds". */
const inside = (name: string) => name.replace(/^(?:The|Your)\b/, (word) => word.toLowerCase());

/** What a widget says instead of a reading it has never had. */
export function missing(name: string, reading: Reading<unknown> | null): string {
  // A clock that is far off makes every secure connection fail.
  if (reading?.clockWrong && reading.health === "offline") return `Set this PC's clock right to reach ${name}.`;
  switch (reading?.health) {
    case "offline":
      return connected() ? `Can’t reach ${inside(name)}. Trying again soon.` : "This PC is offline. It updates once you’re back online.";
    case "limited":
      return `${name} asked us to slow down. Trying again later.`;
    case "refused":
      return `${name} had a problem. Trying again soon.`;
    case "changed":
      return `${name} changed its answers. Kaleo Dock needs an update.`;
    case "old":
      return `${name} sent old data. Trying again soon.`;
    case "missing":
      return `Gone from ${name}, or this sign-in can't see it.`;
    default:
      return `Reading ${name}`;
  }
}

/** What a dock tile says of a reading: a word or two on the tile, and all of it for Narrator. */
export interface Told {
  short: string;
  long: string;
  /** For a small tile without room for `short`. */
  small?: string;
}

const SHORT: Partial<Record<Reading<unknown>["health"], string>> = {
  offline: "Offline",
  limited: "On hold",
  refused: "No answer",
  changed: "Update due",
  missing: "No access",
};

/** "offline", "no answer", "update due": why nothing newer came, or null while nothing is wrong. */
export const whyNot = (reading: Reading<unknown> | null): string | null =>
  (reading && SHORT[reading.health]?.toLowerCase()) ?? null;

/**
 * What is wrong with a tile's reading, or null while nothing is. With an
 * old figure on the tile that is its age, "2h old", from 5 minutes on: a
 * short miss changes nothing to look at.
 */
export function told(reading: Reading<unknown> | null, now: number): Told | null {
  if (!reading) return null;
  const why = reading.health === "offline" && connected() ? "No answer" : SHORT[reading.health];
  if (reading.clockWrong) return { short: "Check clock", long: "this PC's clock is wrong" };
  if (reading.value === null || reading.health === "missing")
    return why === undefined ? null : { short: why, long: why.toLowerCase() };
  const long = stale(reading, now);
  if (long === null || Math.abs(now - (reading.updatedMs ?? 0)) < LATE) return null;
  return { short: oldness(reading, now), long: long.toLowerCase() };
}
