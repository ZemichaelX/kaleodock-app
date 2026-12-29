/**
 * Calendar maths for the Date widget, counted the way the user's regional
 * format says (Windows: first day of the week, and how week 1 is counted).
 * Days are whole local dates; arithmetic runs on UTC day numbers so a
 * daylight-saving change can't shift a day.
 */

/** A local date without a time. */
export interface Day {
  readonly year: number;
  /** 0 is January. */
  readonly month: number;
  readonly date: number;
}

/** How the regional format counts weeks (`CalendarView`). */
export interface WeekRule {
  /** 0 is Monday, 6 is Sunday. */
  readonly firstDay: number;
  /** Week 1 holds 1 January (0), is the first full week (1) or the first with four days (2). */
  readonly firstWeek: number;
}

const DAY_MS = 86_400_000;

/** The day number of `day`, counted from 1 January 1970. */
function serial(day: Day): number {
  return Math.round(Date.UTC(day.year, day.month, day.date) / DAY_MS);
}

function fromSerial(value: number): Day {
  const date = new Date(value * DAY_MS);
  return { year: date.getUTCFullYear(), month: date.getUTCMonth(), date: date.getUTCDate() };
}

/** Today, in local time. */
export function today(now: Date = new Date()): Day {
  return { year: now.getFullYear(), month: now.getMonth(), date: now.getDate() };
}

/** `day` moved by `days`. */
export function addDays(day: Day, days: number): Day {
  return fromSerial(serial(day) + days);
}

/** 0 is Monday, 6 is Sunday. */
export function weekday(day: Day): number {
  // 1 January 1970 was a Thursday (3).
  return (((serial(day) + 3) % 7) + 7) % 7;
}

/** The first day of the week `day` is in. */
export function weekStart(day: Day, rule: WeekRule): Day {
  return addDays(day, -((weekday(day) - rule.firstDay + 7) % 7));
}

/** The first day of week 1 of `year`. */
function weekOneStart(year: number, rule: WeekRule): Day {
  const first: Day = { year, month: 0, date: 1 };
  const start = weekStart(first, rule);
  const daysOfYear = 7 - (serial(first) - serial(start));
  const counts = rule.firstWeek === 0 || (rule.firstWeek === 1 ? daysOfYear === 7 : daysOfYear >= 4);
  return counts ? start : addDays(start, 7);
}

/** The year whose weeks `day`'s week counts in: 1 January 2027 can be in week 53 of 2026. */
export function weekYear(day: Day, rule: WeekRule): number {
  const start = serial(weekStart(day, rule));
  if (start < serial(weekOneStart(day.year, rule))) return day.year - 1;
  if (start >= serial(weekOneStart(day.year + 1, rule))) return day.year + 1;
  return day.year;
}

/** The week number of `day` under `rule`: 1 to 53. */
export function weekNumber(day: Day, rule: WeekRule): number {
  const start = serial(weekStart(day, rule));
  const base = serial(weekOneStart(weekYear(day, rule), rule));
  return Math.floor((start - base) / 7) + 1;
}

/** How many weeks `year` has under `rule`: 52 or 53. */
export function weeksInYear(year: number, rule: WeekRule): number {
  return (serial(weekOneStart(year + 1, rule)) - serial(weekOneStart(year, rule))) / 7;
}

export function daysInYear(year: number): number {
  return serial({ year: year + 1, month: 0, date: 1 }) - serial({ year, month: 0, date: 1 });
}

/** 1 for 1 January. */
export function dayOfYear(day: Day): number {
  return serial(day) - serial({ year: day.year, month: 0, date: 1 }) + 1;
}

export function sameDay(a: Day, b: Day): boolean {
  return a.year === b.year && a.month === b.month && a.date === b.date;
}

/** The days of the week `day` is in, first day first. */
export function weekOf(day: Day, rule: WeekRule): Day[] {
  const start = weekStart(day, rule);
  return Array.from({ length: 7 }, (_, index) => addDays(start, index));
}

/** The month of `day` as whole weeks: each row starts on the first day of the week. */
export function monthGrid(day: Day, rule: WeekRule): Day[][] {
  const first: Day = { year: day.year, month: day.month, date: 1 };
  const last = addDays({ year: day.year, month: day.month + 1, date: 1 }, -1);
  const rows: Day[][] = [];
  for (let start = weekStart(first, rule); serial(start) <= serial(last); start = addDays(start, 7)) {
    rows.push(Array.from({ length: 7 }, (_, index) => addDays(start, index)));
  }
  return rows;
}

/** Milliseconds from `now` to the next local midnight, plus a moment. */
export function untilMidnight(now: Date = new Date()): number {
  const next = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 0, 0, 1);
  return Math.max(1000, next.getTime() - now.getTime());
}

/** A local date as a Date at noon (safe for formatting in any zone). */
export function asDate(day: Day): Date {
  return new Date(day.year, day.month, day.date, 12);
}
