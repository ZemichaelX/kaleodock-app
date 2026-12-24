// The clock flyout's month (Figma 882:43448): its weeks from the locale's
// first day, the ISO week number, and the names Intl gives the locale.
import { dates } from "../zone/dates";

/** A day in the month's grid. */
export interface CalendarDay {
  /** Midnight, local time. */
  date: Date;
  /** Part of the month shown; the days before and after fill its weeks. */
  inMonth: boolean;
  today: boolean;
}

interface WeekInfo {
  /** 1 is Monday, 7 Sunday. */
  firstDay: number;
}

/** Intl.Locale's week data, where the engine has it (a getter in older engines, a method now). */
interface LocaleWithWeek {
  getWeekInfo?: () => WeekInfo;
  weekInfo?: WeekInfo;
}

/** The locale's first day of the week, as `Date.getDay` counts (0 is Sunday); Monday where unknown. */
export function firstDayOfWeek(locales: string[]): number {
  for (const tag of locales) {
    try {
      const locale = new Intl.Locale(tag) as Intl.Locale & LocaleWithWeek;
      const info = locale.getWeekInfo?.() ?? locale.weekInfo;
      if (info) return info.firstDay % 7;
    } catch {
      // Not a tag Intl reads: the next one.
    }
  }
  return 1;
}

function sameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

/** The weeks of `month` (0 to 11) of `year`, each starting on `firstDay`. */
export function monthWeeks(year: number, month: number, firstDay: number, today: Date): CalendarDay[][] {
  const first = new Date(year, month, 1);
  const lead = (first.getDay() - firstDay + 7) % 7;
  const days = new Date(year, month + 1, 0).getDate();
  const weeks: CalendarDay[][] = [];
  const count = Math.ceil((lead + days) / 7) * 7;
  for (let at = 0; at < count; at++) {
    const date = new Date(year, month, 1 - lead + at);
    if (at % 7 === 0) weeks.push([]);
    weeks[weeks.length - 1]?.push({ date, inMonth: date.getMonth() === month, today: sameDay(date, today) });
  }
  return weeks;
}

/** The ISO 8601 week number of `date`: weeks start on Monday, week 1 has the year's first Thursday. */
export function isoWeek(date: Date): number {
  const day = new Date(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()));
  const weekday = (day.getUTCDay() + 6) % 7;
  // The Thursday of this week decides the year it belongs to.
  day.setUTCDate(day.getUTCDate() - weekday + 3);
  const firstThursday = new Date(Date.UTC(day.getUTCFullYear(), 0, 4));
  const offset = (firstThursday.getUTCDay() + 6) % 7;
  firstThursday.setUTCDate(firstThursday.getUTCDate() - offset + 3);
  return 1 + Math.round((day.getTime() - firstThursday.getTime()) / (7 * 86_400_000));
}

/** The weekdays from `firstDay`: a letter to show and the whole name to read. */
export function weekdayNames(locales: string[], firstDay: number): { short: string; long: string }[] {
  const narrow = dates(locales, { weekday: "narrow" });
  const long = dates(locales, { weekday: "long" });
  // 4 January 2026 is a Sunday.
  return Array.from({ length: 7 }, (_, at) => {
    const date = new Date(2026, 0, 4 + ((firstDay + at) % 7));
    return { short: narrow.format(date), long: long.format(date) };
  });
}
