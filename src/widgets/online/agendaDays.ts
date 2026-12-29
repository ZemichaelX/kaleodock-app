// What the three calendar widgets work out of the user's events.
import { localesOf } from "../../tray/clock";
import { CLOSE, daysApart, isOver } from "../agenda";
import type { AgendaEvent } from "../agenda";
import { apart } from "../apart";
import { letters } from "../local/figure";
import { dates } from "../../zone/dates";

/** A call can be joined from this long before it starts. */
const EARLY = 15 * 60_000;

/** Midnight, `days` after `now`'s, on this PC's clock. */
export function midnight(now: number, days = 0): number {
  const date = new Date(now);
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days).getTime();
}

const byStart = (a: AgendaEvent, b: AgendaEvent) => a.startMs - b.startMs;

/** The events of the day that is `days` after `now`'s: timed ones in order, then all-day ones. */
export function eventsOn(events: readonly AgendaEvent[], now: number, days = 0): AgendaEvent[] {
  const from = midnight(now, days);
  const to = midnight(now, days + 1);
  const there = events
    .filter((event) => event.startMs < to && (event.endMs > from || event.startMs >= from))
    .sort(byStart);
  return [...there.filter((event) => !event.allDay), ...there.filter((event) => event.allDay)];
}

export interface AgendaDay {
  /** Midnight. */
  at: number;
  today: boolean;
  /** What is still to come that day, or on. */
  events: AgendaEvent[];
}

/** Today and the six days after it, without what is over. */
export function weekAhead(events: readonly AgendaEvent[], now: number): AgendaDay[] {
  return Array.from({ length: 7 }, (_, days) => ({
    at: midnight(now, days),
    today: days === 0,
    events: eventsOn(events, now, days).filter((event) => !isOver(event, now)),
  }));
}

/** How many events the days hold; one of three days counts once. */
export function countOf(days: readonly AgendaDay[]): number {
  return new Set(days.flatMap((day) => day.events)).size;
}

export const isOn = (event: AgendaEvent, now: number): boolean => event.startMs <= now && !isOver(event, now);

/** Whether pressing Join gets you somewhere: it is on, or about to start. */
export const canJoin = (event: AgendaEvent, now: number): boolean =>
  event.link !== null && !isOver(event, now) && event.startMs - now <= EARLY;

/**
 * The call Join meeting is about: one that starts within 5 minutes, else
 * the one that is on (the latest to start), else the next one.
 */
export function callOf(events: readonly AgendaEvent[], now: number): AgendaEvent | null {
  const calls = events.filter((event) => event.link !== null && !event.allDay && !isOver(event, now)).sort(byStart);
  const next = calls.find((call) => call.startMs > now) ?? null;
  const on = calls.findLast((call) => call.startMs <= now) ?? null;
  return next && next.startMs - now <= CLOSE ? next : (on ?? next);
}

/** An event in the day's timeline, in hours from midnight. */
export interface Block {
  event: AgendaEvent;
  from: number;
  to: number;
  /** Which of `lanes` side by side; events at the same time share the width. */
  lane: number;
  lanes: number;
}

/** The least height a block needs for one line, in hours. */
const LEAST = 0.4;

/** The day's timed events, side by side where they overlap. */
export function timeline(events: readonly AgendaEvent[], now: number): Block[] {
  const start = midnight(now);
  const end = midnight(now, 1);
  // By the clock on the wall, so that a day of 23 or 25 hours fits its lines.
  const hour = (ms: number) => {
    if (ms <= start) return 0;
    if (ms >= end) return 24;
    const date = new Date(ms);
    return date.getHours() + date.getMinutes() / 60;
  };
  const blocks: Block[] = [];
  // Those that overlap one another, and where each of their lanes ends.
  let group: Block[] = [];
  let ends: number[] = [];
  const close = () => {
    for (const block of group) block.lanes = ends.length;
    blocks.push(...group);
    group = [];
    ends = [];
  };
  for (const event of eventsOn(events, now).filter((one) => !one.allDay)) {
    const from = Math.min(hour(event.startMs), 24 - LEAST);
    const to = Math.max(hour(event.endMs), from + LEAST);
    if (ends.every((lane) => lane <= from)) close();
    const free = ends.findIndex((lane) => lane <= from);
    const lane = free === -1 ? ends.length : free;
    ends[lane] = to;
    group.push({ event, from, to, lane, lanes: 1 });
  }
  close();
  return blocks;
}

/** The first hour the timeline shows: two before now, and five in all. */
export const firstHour = (now: number): number => Math.min(20, Math.max(0, new Date(now).getHours() - 2));

/** "AM" of "Alex Morgan". */
export function initials(name: string): string {
  const words = name.split(/[\s.,_-]+/).filter((word) => word !== "");
  const letter = (word: string | undefined) => (/^./su.exec(word ?? "")?.[0] ?? "").toLocaleUpperCase();
  return letter(words[0]) + (words.length > 1 ? letter(words.at(-1)) : "");
}

const LATIN = /\p{Script=Latin}/u;

/** How the user's region writes days. */
export interface DayWords {
  /** "Saturday". */
  weekday: (at: number) => string;
  /** "Sat". */
  short: (at: number) => string;
  /** "December". */
  month: (at: number) => string;
  /** "5 December". */
  date: (at: number) => string;
  /** "5". */
  number: (at: number) => string;
  /** "Sat 5". */
  day: (at: number) => string;
  /** The same in 40 px: "Sat 5", or the calendar's one letter where the short names are long ones, as in Arabic. */
  cell: (at: number) => string;
  /** "5 to 11 Dec", "29 Dec to 4 Jan", "Dec 5 to 11". */
  range: (from: number, to: number) => string;
}

const WIDE = /[\p{Script=Ethiopic}\p{Script=Tamil}\p{Script=Malayalam}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Bengali}\p{Script=Gujarati}\p{Script=Oriya}\p{Script=Sinhala}\p{Script=Khmer}\p{Script=Myanmar}]/u;

export function dayWords(locale: string): DayWords {
  const locales = localesOf(locale);
  const make = (options: Intl.DateTimeFormatOptions) => {
    const format = dates(locales, options);
    return (at: number) => format.format(at);
  };
  const weekday = make({ weekday: "long" });
  const short = make({ weekday: "short" });
  // The number alone, not "22日", and in the region's own calendar: Persian's 1 Dey is 22 December.
  const dayOf = dates(locales, { day: "numeric" });
  const number = (at: number) => dayOf.formatToParts(at).find((part) => part.type === "day")?.value ?? dayOf.format(at);
  const month = make({ month: "long" });
  const narrow = make({ weekday: "narrow" });
  const segments = new Intl.Segmenter(locales, { granularity: "grapheme" });
  const lettersOf = (name: string) => Array.from(segments.segment(name), (part) => part.segment);
  const week = [0, 1, 2, 3, 4, 5, 6].map((day) => short(day * 24 * 60 * 60_000));
  // Arabic, Persian or Vietnamese have no name as short as "Tue", and Amharic or Malayalam letters are twice as wide.
  const isLong = week.some((name) => lettersOf(name).length > 4 || (WIDE.test(name) && name.length > 2));
  const letter = (at: number) => {
    const [name, one] = [short(at), narrow(at)];
    // Windows has no letters for some languages, Urdu for one, and gives English ones.
    return LATIN.test(one) && !LATIN.test(name) ? (lettersOf(name)[0] ?? name) : one;
  };
  const both = dates(locales, { day: "numeric", month: "short" });
  const parts = both.formatToParts(0).map((part) => part.type);
  const dayFirst = parts.indexOf("day") < parts.indexOf("month");
  return {
    weekday,
    short,
    number,
    month,
    date: make({ day: "numeric", month: "long" }),
    day: (at) => `${short(at)} ${number(at)}`,
    cell: (at) => `${isLong ? letter(at) : short(at)} ${number(at)}`,
    range: (from, to) => {
      const same = month(from) === month(to);
      return `${same && dayFirst ? number(from) : both.format(from)} to ${same && !dayFirst ? number(to) : both.format(to)}`;
    },
  };
}

/** "Sun, 11:00", "Today, 22:15", "Fri, all day", "Now". */
export function whenWord(
  event: AgendaEvent,
  day: number,
  now: number,
  words: DayWords,
  time: (date: Date) => string,
): string {
  if (!event.allDay && isOn(event, now)) return "Now";
  const name = daysApart(now, day) === 0 ? "Today" : apart(words.short(day));
  return event.allDay || event.startMs < day ? `${name}, all day` : `${name}, ${time(new Date(event.startMs))}`;
}

/** "Now, until 22:00", "Until 11:00 ከሰዓት" where that is long, "22:15 to 23:00", "All day". */
export function todayLine(event: AgendaEvent, now: number, time: (date: Date) => string): string {
  if (event.allDay) return "All day";
  const end = time(new Date(event.endMs));
  if (isOn(event, now)) return event.endMs <= event.startMs ? "Now" : letters(end) > 8 ? `Until ${end}` : `Now, until ${end}`;
  return event.endMs > event.startMs ? `${time(new Date(event.startMs))} to ${end}` : time(new Date(event.startMs));
}
