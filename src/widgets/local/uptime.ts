// How long Windows has run, and the hours it was on this week.
import { useEffect, useState } from "react";
import type { CalendarView } from "../../ipc/bindings";
import type { LocalCore, Stretch, Uptime } from "./core";
import { DAY, HOUR, MINUTE, dayMonth, daysBetween, midnight, spanText, timeText, weekday } from "./when";

/** How often it is read again while it can be seen: it only changes when the PC sleeps or an update comes. */
const READ_EVERY = 5 * MINUTE;

/** Read when it is first seen and every few minutes after; `history` asks for the event log too. */
export function useUptime(read: LocalCore["readUptime"], history: boolean, now: number, fixed: Uptime | undefined): Uptime | null {
  const [uptime, setUptime] = useState<Uptime | null>(null);
  const turn = Math.floor(now / READ_EVERY);
  useEffect(() => {
    if (fixed !== undefined || !read) return undefined;
    let gone = false;
    read(history).then(
      (value) => {
        if (!gone && value) setUptime(value);
      },
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [read, history, turn, fixed]);
  return fixed ?? uptime;
}

/** "3d 6h 15m", without the parts that are nothing. */
export function wholeSpan(ms: number): string {
  const days = Math.floor(ms / DAY);
  const rest = ms - days * DAY;
  if (days === 0) return spanText(rest);
  return rest < MINUTE ? `${String(days)}d` : `${String(days)}d ${spanText(rest)}`;
}

/** "Since 09:12", "Since Wed 15:12", or "Since 3 Dec" once a weekday could be either of two. */
export function sinceText(calendar: CalendarView, since: number, now: number): string {
  const days = daysBetween(since, now);
  if (days === 0) return `Since ${timeText(calendar, since)}`;
  if (days < 7) return `Since ${weekday(calendar.locale, since, "short")} ${timeText(calendar, since)}`;
  return `Since ${dayMonth(calendar.locale, since)}`;
}

export interface DayOn {
  /** The day's midnight. */
  at: number;
  /** Milliseconds on. */
  on: number;
}

/** The last seven days, today last, and how long the PC was on in each. */
export function week(on: readonly Stretch[], now: number): DayOn[] {
  return Array.from({ length: 7 }, (_, back) => {
    const at = midnight(now, back - 6);
    const end = Math.min(now, midnight(now, back - 5));
    return { at, on: on.reduce((sum, { from, to }) => sum + Math.max(0, Math.min(to, end) - Math.max(from, at)), 0) };
  });
}

/** "13h"; "40m" under an hour. */
export function hoursText(ms: number): string {
  return ms >= HOUR ? `${String(Math.round(ms / HOUR))}h` : spanText(ms);
}
