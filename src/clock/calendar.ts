// The clock flyout's month (Figma 882:43448): its weeks from the region's
// first day, and the names Intl gives the locale. The number of a week is
// the widgets' (widgets/calendar.ts).
import { dates } from "../zone/dates";

/** A day in the month's grid. */
export interface CalendarDay {
  /** Midnight, local time. */
  date: Date;
  /** Part of the month shown; the days before and after fill its weeks. */
  inMonth: boolean;
  today: boolean;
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
