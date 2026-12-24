// Eye rest (Figma 274:31133): every 20 minutes of use, 20 seconds of
// looking 20 feet away. It starts over by itself, so a rest that came and
// wasn't skipped counts as taken.
import type { Use } from "./activity";
import { began, caughtUp, runs } from "./activity";
import type { Nudge } from "./core";
import type { Store } from "./store";
import { MINUTE, midnight } from "./when";

export const EVERY = 20 * MINUTE;
export const REST = 20_000;
/** A minute away has rested the eyes. */
const AWAY = MINUTE;

interface Mark {
  /** When the twenty minutes begin again. */
  at: number;
  /** "rest": taken by hand then. "skip": the one due then was passed over. */
  kind: "rest" | "skip";
}

export interface Eyes {
  sound: boolean;
  marks: readonly Mark[];
}

const isMark = (value: unknown): value is Mark => {
  const { at, kind } = (value ?? {}) as Partial<Mark>;
  return typeof at === "number" && (kind === "rest" || kind === "skip");
};

export const eyeStore: Store<Eyes> = {
  prefix: "kd.eyes",
  fresh: () => ({ sound: true, marks: [] }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { sound, marks } = value as Record<string, unknown>;
    return { sound: sound !== false, marks: Array.isArray(marks) ? marks.filter(isMark) : [] };
  },
};

export interface EyeDay {
  /** When the rest going on is over. */
  until: number | null;
  now: number;
  /** The last rest, or when the use began. */
  since: number;
  due: number;
  rests: number;
  skipped: number;
}

export function eyeDay({ marks }: Eyes, use: Use, ticked: number): EyeDay {
  const last = marks.at(-1);
  const now = last?.kind === "rest" ? caughtUp(ticked, last.at) : ticked;
  const from = Math.max(began(use, AWAY, now), last?.at ?? 0);
  // Skipped ahead: the next one is after the one that was passed over.
  const since = from > now ? from : from + Math.floor((now - from) / EVERY) * EVERY;
  const byHand = last?.kind === "rest" && since === last.at;
  const resting = now >= since && now < since + REST && (byHand || since > from);

  const today = midnight(now);
  const mine = marks.filter(({ at }) => at >= today);
  let rests = mine.filter(({ kind }) => kind === "rest").length;
  const all = runs(use.day, AWAY).filter(({ to }) => to >= today);
  all.forEach(({ from: start, to }, at) => {
    const end = at === all.length - 1 && now - to < AWAY + MINUTE ? now : to;
    let after = Math.max(start, today);
    for (const mark of mine) {
      // A skip is set ahead, at the time it passed over.
      if (mark.at < after || mark.at > end + (mark.kind === "skip" ? EVERY : 0)) continue;
      // The one due at the mark itself is the mark's.
      rests += Math.max(0, Math.ceil((mark.at - after) / EVERY) - 1);
      after = mark.at;
    }
    rests += Math.max(0, Math.floor((end - after) / EVERY));
  });
  return {
    until: resting ? since + REST : null,
    now,
    since,
    due: since + EVERY,
    rests,
    skipped: mine.filter(({ kind }) => kind === "skip").length,
  };
}

function mark(was: Eyes, one: Mark, now: number): Eyes {
  const today = midnight(now);
  return { ...was, marks: [...was.marks.filter(({ at }) => at >= today), one] };
}

export const restNow = (was: Eyes, at: number): Eyes => mark(was, { at, kind: "rest" }, at);

/** Passes over the rest going on, or else the next one. */
export function skipRest(was: Eyes, day: EyeDay, at: number): Eyes {
  const last = was.marks.at(-1);
  if (day.until === null) return mark(was, { at: day.due, kind: "skip" }, at);
  const byHand = last?.kind === "rest" && last.at === day.since;
  return mark(byHand ? { ...was, marks: was.marks.slice(0, -1) } : was, { at: day.since, kind: "skip" }, at);
}

export function eyeNudge({ sound, marks }: Eyes): Nudge {
  return { every: EVERY / MINUTE, rest: AWAY / MINUTE, again: false, lasts: REST / 1000, from: marks.at(-1)?.at ?? 0, snoozed: null, sound };
}
