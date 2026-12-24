// Dates and spans of time as the widgets write them, in the user's
// regional format.
import type { CalendarView } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { dates } from "../../zone/dates";
import type { Dates } from "../../zone/dates";

export const MINUTE = 60_000;
export const HOUR = 60 * MINUTE;
export const DAY = 24 * HOUR;

const formats = new Map<string, Dates>();

function format(locale: string, options: Intl.DateTimeFormatOptions): Dates {
  const key = `${locale} ${JSON.stringify(options)}`;
  let made = formats.get(key);
  if (!made) {
    made = dates(localesOf(locale), options);
    formats.set(key, made);
  }
  return made;
}

/** A date written with `options`, without the comma some formats put after the weekday. */
export function written(locale: string, options: Intl.DateTimeFormatOptions, ms: number): string {
  return format(locale, options).format(ms).replace(/^(\p{L}+\.?), /u, "$1 ");
}

/** The year too, for a date a year or more from `now`: without it, it reads as one of these months. */
const far = (ms: number, now: number): Intl.DateTimeFormatOptions => (Math.abs(ms - now) >= 364 * DAY ? { year: "numeric" } : {});

export const shortDay = (locale: string, ms: number, now = ms) => written(locale, { weekday: "short", day: "numeric", month: "short", ...far(ms, now) }, ms);
export const longDay = (locale: string, ms: number, now = ms) => written(locale, { weekday: "long", day: "numeric", month: "long", ...far(ms, now) }, ms);
export const dayMonth = (locale: string, ms: number, now = ms) => written(locale, { day: "numeric", month: "short", ...far(ms, now) }, ms);
export const weekday = (locale: string, ms: number, width: "narrow" | "short" | "long" = "long") => written(locale, { weekday: width }, ms);

type Clock = Pick<CalendarView, "locale" | "hour12">;

/** A time as its figures and, on a 12 hour clock, its half of the day: {"9:27", "pm"}. */
export function timeParts({ locale, hour12 }: Clock, ms: number, timeZone?: string): { clock: string; half: string } {
  const parts = format(locale, {
    hour: hour12 ? "numeric" : "2-digit",
    minute: "2-digit",
    hour12,
    ...(timeZone === undefined ? {} : { timeZone }),
  }).formatToParts(ms);
  const half = parts.find((part) => part.type === "dayPeriod")?.value ?? "";
  const clock = parts
    .filter((part) => part.type !== "dayPeriod")
    .map((part) => part.value)
    .join("")
    .trim();
  return { clock, half };
}

export function timeText(clock: Clock, ms: number, timeZone?: string): string {
  const parts = timeParts(clock, ms, timeZone);
  return parts.half === "" ? parts.clock : `${parts.clock} ${parts.half}`;
}

/** "5d 11h", "9h 33m", "12m": the two largest units, rounded down to the minute. */
export function spanText(ms: number): string {
  const minutes = Math.floor(Math.max(0, ms) / MINUTE);
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor(minutes / 60) % 24;
  const text = (value: number, unit: string) => (value > 0 ? `${String(value)}${unit}` : "");
  const pair = days > 0 ? [text(days, "d"), text(hours, "h")] : [text(hours, "h"), text(minutes % 60, "m")];
  return pair.filter((part) => part !== "").join(" ") || "0m";
}

/** Whole minutes left: a time 30 seconds off is a minute away, as a clock without seconds reads it. */
export function untilMinute(at: number, now: number): number {
  return Math.floor(at / MINUTE) * MINUTE - Math.floor(now / MINUTE) * MINUTE;
}

/** Local midnight at the start of the day `ms` is in, `days` later. */
export function midnight(ms: number, days = 0): number {
  const date = new Date(ms);
  return new Date(date.getFullYear(), date.getMonth(), date.getDate() + days).getTime();
}

/** How many midnights lie between two times. */
export function daysBetween(from: number, to: number): number {
  return Math.round((midnight(to) - midnight(from)) / DAY);
}

const two = (value: number) => String(value).padStart(2, "0");

/** For a date field: "2026-12-11". */
export function dateField(ms: number): string {
  const date = new Date(ms);
  return `${String(date.getFullYear()).padStart(4, "0")}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** For a time field: "09:00". */
export function timeField(ms: number): string {
  const date = new Date(ms);
  return `${two(date.getHours())}:${two(date.getMinutes())}`;
}

/** What a date and a time field hold, or null while either can't be read. */
export function fromFields(date: string, time: string): number | null {
  const day = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date);
  const clock = /^(\d{2}):(\d{2})/.exec(time);
  if (!day || !clock) return null;
  const ms = new Date(Number(day[1]), Number(day[2]) - 1, Number(day[3]), Number(clock[1]), Number(clock[2])).getTime();
  return Number.isNaN(ms) ? null : ms;
}
