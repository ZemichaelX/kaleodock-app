import { lengthText } from "../island/length";
import type { AgendaGuest, AgendaView, LinkAnswer, LinkLeft, WidgetSize } from "../ipc/bindings";
import { localesOf, shortTimeFormatter } from "../tray/clock";
import { apart } from "./apart";
import { dates } from "../zone/dates";

/** The Island shows an event from this long before it starts (docs/island-2.md). */
export const SOON = 30 * 60_000;
/** It stays as "Now" for this long after the start. */
export const NOW_FOR = 5 * 60_000;
/** Above a running timer from this long before the start. */
export const CLOSE = 5 * 60_000;

const DAY = 24 * 3_600_000;

/** One event as the widget and the Island use it. */
export interface AgendaEvent {
  title: string;
  startMs: number;
  endMs: number;
  allDay: boolean;
  location: string | null;
  notes: string | null;
  /** The page that joins its video call. */
  link: string | null;
  guests: AgendaGuest[];
}

/** Why a pasted calendar link wasn't kept. */
export type LinkProblem = Extract<LinkAnswer, "notLoaded" | "notReached" | "busy" | "notSaved">;

/** Whether the form stays open to say what went wrong. */
export const isProblem = (answer: LinkAnswer): answer is LinkProblem =>
  answer === "notLoaded" || answer === "notReached" || answer === "busy" || answer === "notSaved";

/** What the form says then. */
export function linkProblem(answer: LinkProblem, size: WidgetSize): string {
  if (answer === "notSaved") return "Couldn’t save the link. Try again.";
  // The server's own trouble: the link may be fine.
  if (answer === "busy")
    return size === "S"
      ? "The calendar had a problem. Try again in a few minutes."
      : "Your calendar’s server has a problem right now. Try again in a few minutes.";
  // Without a connection nobody can say whether the link is good.
  if (answer === "notReached")
    return size === "S"
      ? "Can’t reach it. Check your internet connection."
      : "Can’t reach your calendar. Check your internet connection and this PC’s clock.";
  return size === "S"
    ? "That link did not load. Use the secret address that ends in .ics."
    : "That link did not load. Check that it ends in .ics and is the secret address, not the public one.";
}

/** What a calendar widget says when the link's file couldn't be deleted after Remove, or read at the start. */
export function leftText(left: LinkLeft, size: WidgetSize): string {
  if (left === "unread")
    return size === "S"
      ? "Can’t read your calendar link. Quit Kaleo Dock and start it again."
      : "Kaleo Dock can’t read your calendar link right now. Quit and start it again.";
  if (left === "unused")
    return size === "S"
      ? "Removed, but its link couldn’t be deleted."
      : "Calendar removed, but its link couldn’t be deleted from this PC. Kaleo Dock won’t use it.";
  return size === "S"
    ? "The link couldn’t be deleted. It comes back at the next start."
    : "The link couldn’t be deleted from this PC. The calendar comes back at the next start: remove it again then.";
}

/** The calendar's events with their times; one without a start is dropped. */
export function eventsOf(view: AgendaView | null): AgendaEvent[] {
  return (view?.events ?? []).flatMap((event) =>
    event.startMs === null
      ? []
      : [
          {
            title: event.title.trim() === "" ? "No title" : event.title,
            startMs: event.startMs,
            endMs: event.endMs ?? event.startMs,
            allDay: event.allDay,
            location: event.location ?? null,
            notes: event.notes ?? null,
            link: event.link ?? null,
            guests: event.guests ?? [],
          },
        ],
  );
}

/** When an event can be said to be over: its end, or a moment after a start-only event begins. */
function over(event: AgendaEvent): number {
  return Math.max(event.endMs, event.startMs + NOW_FOR);
}

/**
 * The event that is on or comes next. An all-day event only counts when no
 * timed one is left: a birthday would be "now" all day.
 */
export function nextEvent(
  events: readonly AgendaEvent[],
  now: number,
): AgendaEvent | null {
  let best: AgendaEvent | null = null;
  for (const event of events) {
    if (over(event) <= now) continue;
    if (
      !best ||
      (event.allDay === best.allDay
        ? event.startMs < best.startMs
        : best.allDay)
    )
      best = event;
  }
  return best;
}

/** The timed events that start after `event`, in order. */
export function laterEvents(
  events: readonly AgendaEvent[],
  event: AgendaEvent,
): AgendaEvent[] {
  return events
    .filter(
      (other) =>
        !other.allDay && other !== event && other.startMs >= event.startMs,
    )
    .sort((a, b) => a.startMs - b.startMs);
}

/** Whether an event is over by `now`. */
export const isOver = (event: AgendaEvent, now: number): boolean => over(event) <= now;

/** Whole local days from `now`'s date to `time`'s. */
export function daysApart(now: number, time: number): number {
  const a = new Date(now);
  const b = new Date(time);
  const start = Date.UTC(a.getFullYear(), a.getMonth(), a.getDate());
  const end = Date.UTC(b.getFullYear(), b.getMonth(), b.getDate());
  return Math.round((end - start) / DAY);
}

/** How a time reads in the user's regional format. */
export interface Words {
  time: (date: Date) => string;
  weekday: (date: Date) => string;
}

export function wordsFor(locale: string, hour12: boolean): Words {
  const time = shortTimeFormatter({ locale, hour12, seconds: false });
  const weekday = dates(localesOf(locale), {
    weekday: "long",
  });
  return { time: (date) => apart(time(date)), weekday: (date) => apart(weekday.format(date)) };
}

/** "Today", "Tomorrow" or the weekday. */
export function dayWord(words: Words, time: number, now: number): string {
  const apart = daysApart(now, time);
  if (apart === 0) return "Today";
  if (apart === 1) return "Tomorrow";
  return words.weekday(new Date(time));
}

/** "Now", "In 48 min", "In 2h 10m", "Tomorrow" or the weekday. */
export function untilWord(
  words: Words,
  event: AgendaEvent,
  now: number,
): string {
  if (event.allDay) return dayWord(words, Math.max(event.startMs, now), now);
  if (event.startMs <= now) return "Now";
  const minutes = Math.ceil((event.startMs - now) / 60_000);
  if (minutes >= 60 && daysApart(now, event.startMs) > 0)
    return dayWord(words, event.startMs, now);
  return `In ${lengthText(minutes)}`;
}

/** "22:15 to 23:00", or the start alone when the event has no length. */
export function span(words: Words, event: AgendaEvent): string {
  if (event.allDay) return "all day";
  const start = words.time(new Date(event.startMs));
  return event.endMs > event.startMs
    ? `${start} to ${words.time(new Date(event.endMs))}`
    : start;
}

/** "Then free until 11:00 tomorrow", after the event ends. */
export function freeAfter(
  words: Words,
  events: readonly AgendaEvent[],
  event: AgendaEvent,
): string {
  if (event.allDay) return "Nothing with a time this week";
  const end = Math.max(event.endMs, event.startMs);
  const next = events
    .filter((other) => !other.allDay && other.startMs >= end && other !== event)
    .reduce<AgendaEvent | null>(
      (best, other) => (!best || other.startMs < best.startMs ? other : best),
      null,
    );
  if (!next) return "Then free all week";
  const time = words.time(new Date(next.startMs));
  if (next.startMs === end) return "Then straight into the next";
  const apart = daysApart(end, next.startMs);
  if (apart === 0) return `Then free until ${time}`;
  if (apart === 1) return `Then free until ${time} tomorrow`;
  return `Then free until ${words.weekday(new Date(next.startMs))}, ${time}`;
}

/**
 * The Island's Next event (docs/island-2.md, section 2): from 30 minutes
 * before it starts until 5 minutes after, while it hasn't ended.
 */
export function islandEvent(
  events: readonly AgendaEvent[],
  now: number,
): AgendaEvent | null {
  for (const event of [...events].sort((a, b) => a.startMs - b.startMs)) {
    if (event.allDay) continue;
    if (now < event.startMs - SOON) return null;
    if (now < event.startMs + NOW_FOR && now < over(event)) return event;
  }
  return null;
}

/** When what `islandEvent` returns can next change: a start, the 5 minutes after it, or the next minute. */
export function nextChange(
  events: readonly AgendaEvent[],
  now: number,
): number | null {
  const live = islandEvent(events, now);
  if (live) return (Math.floor(now / 60_000) + 1) * 60_000;
  let soonest: number | null = null;
  for (const event of events) {
    if (event.allDay) continue;
    const at = event.startMs - SOON;
    if (at > now && (soonest === null || at < soonest)) soonest = at;
  }
  return soonest;
}
