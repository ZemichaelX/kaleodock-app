// Screen time's sums, and the most used apps for Quick launcher.
import { useEffect, useState } from "react";
import type { AppName, LocalCore, Usage } from "./core";
import { useTick } from "./ticker";
import { HOUR, MINUTE, daysBetween, midnight, spanText, weekday } from "./when";

const QUARTER = 15 * MINUTE;

/** The times as noted last, read again each minute the widget can be seen. */
export function useUsage(core: Pick<LocalCore, "readUsage">, fixed: Usage | undefined, fixedNow: number | undefined): { usage: Usage | null; now: number } {
  const [usage, setUsage] = useState<Usage | null>(null);
  const now = useTick("minute", fixedNow);
  const read = core.readUsage;
  useEffect(() => {
    if (fixed || !read) return undefined;
    let gone = false;
    void read().then((next) => {
      if (!gone) setUsage(next);
    });
    return () => {
      gone = true;
    };
  }, [read, fixed, now]);
  return { usage: fixed ?? usage, now };
}

/** The time in front from `from` to `to`. A quarter that `to` is in counts by its share, except the one going on. */
function between(usage: Usage, from: number, to: number, now: number): number {
  return usage.slots.reduce((sum, { at, ms }) => {
    if (at < from || at >= to) return sum;
    const whole = at + QUARTER <= to || to >= now;
    return sum + (whole ? ms : ms * ((to - at) / QUARTER));
  }, 0);
}

export interface AppTime extends AppName {
  ms: number;
}

/** The apps used between two times, the most used first. Two entries of one app, found under two names of its program, are one. */
export function appsUsed(usage: Usage, from: number, to: number): AppTime[] {
  const times = new Map<string, AppTime>();
  for (const { at, app, ms } of usage.slots) {
    const known = usage.apps[app];
    if (!known || at < from || at >= to) continue;
    const had = times.get(known.id);
    times.set(known.id, { ...known, ms: (had?.ms ?? 0) + ms });
  }
  return [...times.values()].filter(({ ms }) => ms >= MINUTE).sort((a, b) => b.ms - a.ms);
}

export interface Times {
  total: number;
  apps: AppTime[];
  /** Each hour or day, the last one going on. */
  bars: number[];
  /** What stands under the first, the middle and the last bar; the middle one's place is a share of the width. */
  first: string;
  middle: { words: string; share: number } | null;
  last: string;
  /** "38 m under Friday"; null with nothing to compare with. */
  beside: string | null;
}

/** Hours aren't turned into days: "29h", "5h 12m", "0m". */
export function hoursText(ms: number): string {
  if (ms < 24 * HOUR) return ms < MINUTE ? "0m" : spanText(ms);
  return `${String(Math.floor(ms / HOUR))}h`;
}

/** An app's own time, its minutes in two figures so that a column of them lines up: "2h 05m". */
export function columnText(ms: number): string {
  return hoursText(ms).replace(/^(\d+h )(\d)m$/, "$10$2m");
}

/** "38 m", "1h 5m". */
const far = (ms: number): string => (ms < HOUR ? `${String(Math.floor(ms / MINUTE))} m` : hoursText(ms));

function compare(ms: number, was: number, name: string): string {
  const more = ms - was;
  if (Math.abs(more) < MINUTE) return `Same as ${name}`;
  return `${far(Math.abs(more))} ${more < 0 ? "under" : "over"} ${name}`;
}

/** At least so many hours are drawn, so that a morning's one bar isn't as wide as the widget. */
const HOURS = 8;

/** How the day compared with is called: "Monday" or "Mon". */
type DayWords = "long" | "short";

/** Today: its hours from the first one used, and the last day the PC was used, up to this time of day. */
export function todayTimes(usage: Usage, now: number, locale: string, hourText: (ms: number) => string, day: DayWords): Times {
  const start = midnight(now);
  const hour = new Date(now).getHours();
  const at = (hours: number) => new Date(start).setHours(hours);
  const first = usage.slots.find((slot) => slot.at >= start && slot.ms > 0);
  const from = Math.max(0, Math.min(first ? new Date(first.at).getHours() : hour, hour - HOURS + 1));
  const total = between(usage, start, now, now);
  const before = [...usage.slots].reverse().find((slot) => slot.at < start && slot.ms > 0);
  let beside: string | null = null;
  if (before && daysBetween(before.at, now) < 7) {
    const start = midnight(before.at);
    const then = new Date(now);
    const until = new Date(start).setHours(then.getHours(), then.getMinutes());
    const name = weekday(locale, start, day);
    beside = compare(total, between(usage, start, until, now), name);
  }
  const count = hour - from + 1;
  const middle = Math.floor(count / 2);
  return {
    total,
    apps: appsUsed(usage, start, now),
    bars: Array.from({ length: count }, (_, past) => between(usage, at(from + past), at(from + past + 1), now)),
    first: hourText(at(from)),
    middle: middle >= 3 ? { words: hourText(at(from + middle)), share: middle / count } : null,
    last: "Now",
    beside,
  };
}

/** The calendar's week so far, and the one before up to the same time. `firstDay` is Windows' (0 is Monday). */
export function weekTimes(usage: Usage, now: number, locale: string, firstDay: number): Times {
  const past = (new Date(now).getDay() + 6 - firstDay + 7) % 7;
  const start = midnight(now, -past);
  const total = between(usage, start, now, now);
  const then = new Date(now);
  const until = new Date(midnight(now, -7)).setHours(then.getHours(), then.getMinutes());
  const was = between(usage, midnight(start, -7), until, now);
  // Noted since a day of last week: there is no whole week to compare with.
  const known = usage.slots.some((slot) => slot.at < midnight(start, -6));
  return {
    total,
    apps: appsUsed(usage, start, now),
    bars: Array.from({ length: 7 }, (_, day) => between(usage, midnight(start, day), midnight(start, day + 1), now)),
    first: weekday(locale, start, "short"),
    middle: null,
    last: weekday(locale, midnight(start, 6), "short"),
    beside: known ? compare(total, was, "last week") : null,
  };
}
