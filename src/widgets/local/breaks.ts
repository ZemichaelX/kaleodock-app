// Break reminder and Stand up (Figma 274:28814, 274:30190): both count the
// PC's use since the last time away and ask for some after a while.
import type { Snoozed, Use } from "./activity";
import { began, caughtUp, dueAt, gaps, readSnoozed, runs } from "./activity";
import type { Nudge, Stretch } from "./core";
import type { Store } from "./store";
import { MINUTE, midnight } from "./when";

/** A break, and what counts as one. */
export const BREAK = 5 * MINUTE;
/** Away this long counts as a stand. */
export const STAND = 2 * MINUTE;
export const STAND_EVERY = 60 * MINUTE;

export interface Breaks {
  /** Minutes of use between breaks. */
  every: number;
  sound: boolean;
  /** Breaks taken with the button today. */
  taken: readonly Stretch[];
  snoozed: Snoozed;
}

export const EVERY = { least: 5, most: 240 };

const isStretch = (value: unknown): value is Stretch => {
  const { from, to } = (value ?? {}) as Partial<Stretch>;
  return typeof from === "number" && typeof to === "number";
};

export const breakStore: Store<Breaks> = {
  prefix: "kd.break",
  fresh: () => ({ every: 50, sound: true, taken: [], snoozed: null }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { every, sound, taken, snoozed } = value as Record<string, unknown>;
    if (typeof every !== "number" || !(every >= EVERY.least && every <= EVERY.most)) return null;
    return { every, sound: sound !== false, taken: Array.isArray(taken) ? taken.filter(isStretch) : [], snoozed: readSnoozed(snoozed) };
  },
};

export interface BreakDay {
  /** The break going on, taken with the button. */
  on: Stretch | null;
  now: number;
  since: number;
  due: number;
  today: number;
  longest: number;
}

export function breakDay(breaks: Breaks, use: Use, ticked: number): BreakDay {
  const { taken } = breaks;
  const last = taken.at(-1);
  const now = last ? caughtUp(ticked, last.to < last.from + BREAK ? last.to : last.from) : ticked;
  const since = Math.max(began(use, BREAK, now), last?.to ?? 0);
  const today = midnight(now);
  const mine = taken.filter(({ from }) => from >= today);
  const away = gaps(use.day, BREAK, now);
  // A break taken with the button and away from the PC is one break.
  const alone = mine.filter((one) => !away.some(({ from, to }) => from < one.to + MINUTE && to > one.from - MINUTE));
  const all = runs(use.day, BREAK).filter(({ to }) => to >= today);
  const longest = all.map(({ from, to }, at) => {
    const end = at === all.length - 1 && now - to < BREAK ? now : to;
    let start = Math.max(from, today);
    let most = 0;
    for (const one of mine) {
      if (one.from < start || one.from > end) continue;
      most = Math.max(most, one.from - start);
      start = Math.min(one.to, end);
    }
    return Math.max(most, end - start);
  });
  return {
    on: last && now >= last.from && now < last.to ? last : null,
    now,
    since,
    due: dueAt(since, breaks.every * MINUTE, breaks.snoozed),
    today: away.length + alone.length,
    longest: Math.max(0, ...longest),
  };
}

export function takeBreak(was: Breaks, at: number): Breaks {
  const today = midnight(at);
  return { ...was, snoozed: null, taken: [...was.taken.filter(({ from }) => from >= today), { from: at, to: at + BREAK }] };
}

/** Back before the break is over. */
export function endBreak(was: Breaks, at: number): Breaks {
  return { ...was, taken: was.taken.map((one) => (one.from <= at && at < one.to ? { ...one, to: at } : one)) };
}

/** Later than it was due, or than now if that has passed. */
export function later(due: number, at: number, minutes: number): Snoozed {
  return [at, Math.max(due, at) + minutes * MINUTE];
}

export function breakNudge({ every, sound, taken, snoozed }: Breaks): Nudge {
  return { every, rest: BREAK / MINUTE, again: false, lasts: 0, from: taken.at(-1)?.to ?? 0, snoozed: snoozed && [...snoozed], sound };
}

export interface Stands {
  sound: boolean;
  snoozed: Snoozed;
}

export const standStore: Store<Stands> = {
  prefix: "kd.stand",
  fresh: () => ({ sound: true, snoozed: null }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { sound, snoozed } = value as Record<string, unknown>;
    return { sound: sound !== false, snoozed: readSnoozed(snoozed) };
  },
};

/** Every hour, also for who sits on through the first one. */
export function standNudge({ sound, snoozed }: Stands): Nudge {
  return { every: STAND_EVERY / MINUTE, rest: STAND / MINUTE, again: true, lasts: 0, from: 0, snoozed: snoozed && [...snoozed], sound };
}
