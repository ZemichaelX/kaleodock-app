// The month's days and events (src-tauri/src/calendar.rs `month`), from the
// iCal link the calendar widgets share.
import { useEffect, useState } from "react";
import type { AgendaView, CalendarView, LinkLeft } from "../../ipc/bindings";
import { eventsOf, span, wordsFor } from "../agenda";
import type { AgendaEvent } from "../agenda";
import type { MonthCore } from "./core";
import { onClockMoved } from "../useMinute";
import { calendarOld, calendarWait, linkGone } from "../online/calendarState";
import { daysBetween, midnight, timeText, weekday, written } from "./when";

export type MonthEvent = AgendaEvent;

/** The most events the month's reading holds (`MONTH_MOST` in src-tauri/src/calendar.rs): a full one may have left some out, those that are over first. */
export const MOST = 2000;

/** An event's last moment: one that ends at midnight isn't on the next day too. */
const lastOf = (event: MonthEvent) => Math.max(event.startMs, event.endMs - 1);

/** The first moment of the month `now` is in, `later` months on. */
export function monthStart(now: number, later = 0): number {
  const date = new Date(now);
  return new Date(date.getFullYear(), date.getMonth() + later, 1).getTime();
}

/** The events of the month `now` is in, those that reach into it too. */
export function eventsIn(events: readonly MonthEvent[], now: number): MonthEvent[] {
  const from = monthStart(now);
  const to = monthStart(now, 1);
  return events.filter((event) => lastOf(event) >= from && event.startMs < to);
}

/** The days, as their local midnights, that have an event. */
export function busyDays(events: readonly MonthEvent[]): Set<number> {
  const days = new Set<number>();
  for (const event of events) {
    // A year is plenty: a calendar can hold an event without an end in sight.
    const count = Math.min(366, daysBetween(event.startMs, lastOf(event)));
    for (let day = 0; day <= count; day += 1) days.add(midnight(event.startMs, day));
  }
  return days;
}

/** The events on the day of `now`. */
export function eventsOn(events: readonly MonthEvent[], now: number): MonthEvent[] {
  return events.filter((event) => lastOf(event) >= midnight(now) && event.startMs < midnight(now, 1));
}

/** The next `most` events that haven't started, before `until`. */
export function comingEvents(events: readonly MonthEvent[], now: number, most: number, until = Infinity): MonthEvent[] {
  return events
    .filter((event) => event.startMs > now && event.startMs < until)
    .sort((a, b) => a.startMs - b.startMs)
    .slice(0, most);
}

/** "Today", "Mon 14", or "Fri 1 Jan" in another month than `now`'s. */
export function dayText(locale: string, ms: number, now: number): string {
  if (midnight(ms) === midnight(now)) return "Today";
  if (monthStart(ms) !== monthStart(now)) return written(locale, { weekday: "short", day: "numeric", month: "short" }, ms);
  return `${weekday(locale, ms, "short")} ${String(new Date(ms).getDate())}`;
}

/** "Mon 14, 10:00 to 12:00", "Mon 14, all day" or "Mon 14 to Wed 16". */
export function whenText({ locale, hour12 }: Pick<CalendarView, "locale" | "hour12">, event: MonthEvent, now: number): string {
  const day = dayText(locale, event.startMs, now);
  if (daysBetween(event.startMs, lastOf(event)) > 0) return `${day} to ${dayText(locale, lastOf(event), now)}`;
  if (event.allDay) return `${day}, all day`;
  return `${day}, ${span(wordsFor(locale, hour12), event)}`;
}

/** The day of an event that is still to come, with its time if that is today: "Mon 14", "Today, 13:00". */
export function dayLine(calendar: Pick<CalendarView, "locale" | "hour12">, event: MonthEvent, now: number): string {
  const day = dayText(calendar.locale, event.startMs, now);
  return midnight(event.startMs) === midnight(now) ? `${day}, ${timeText(calendar, event.startMs)}` : day;
}

/** `more`: there may be more of them than were counted. */
export const countText = (count: number, more = false) =>
  more ? `${String(count)}+ events` : count === 0 ? "No events" : count === 1 ? "1 event" : `${String(count)} events`;

export interface Month {
  /** A calendar link is set. */
  connected: boolean;
  /** Why there may be a link on the PC although none is connected. */
  linkLeft: LinkLeft | null;
  events: readonly MonthEvent[];
  /** What to say in place of the events, before the first reading. */
  waits: string | null;
  /** The link stopped working before anything was read; `waits` says so. */
  gone: boolean;
  /** What is wrong with the calendar, once its events are old. */
  old: (now: number) => string | null;
}

export function monthOf(view: AgendaView): Month {
  const read = view.updatedMs !== null && view.updatedMs !== 0;
  return {
    connected: view.connected,
    linkLeft: view.linkLeft ?? null,
    events: eventsOf(view),
    waits: read ? null : calendarWait(view),
    gone: linkGone(view),
    old: (now) => (read ? calendarOld(view, now) : null),
  };
}

/** The month as it stands, read again when the calendar changes; null until the first answer. */
export function useMonth(core: MonthCore | undefined, fixed: AgendaView | undefined): Month | null {
  const [month, setMonth] = useState<Month | null>(() => (fixed ? monthOf(fixed) : null));
  useEffect(() => {
    if (!core || fixed) return undefined;
    let live = true;
    const read = () => {
      void core.read().then(
        (view) => {
          if (live) setMonth(monthOf(view));
        },
        () => {
          // The core is going away.
        },
      );
    };
    const stop = core.listen(read);
    // The PC's clock was put right: "PC clock is wrong" is over.
    const deaf = onClockMoved(read);
    read();
    return () => {
      live = false;
      deaf();
      void stop.then((end) => {
        end();
      });
    };
  }, [core, fixed]);
  return month;
}
