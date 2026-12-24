// What the forecast widgets read from MET Norway's hours (Hourly forecast
// 175:986, 5-day forecast 175:2032, UV index 176:1471, Wind 176:2213):
// when it rains, the days ahead, how strong the sun gets and where the wind
// comes from. Times are the PC's, as in the Weather widget.
import type { WeatherHour, WeatherView } from "../../ipc/bindings";
import { allKnown, days, falls, isPlace, isWet, today } from "../weather";
import type { DayRange, Place } from "../weather";
import { plural } from "./words";

const HOUR = 3_600_000;

type Time = (date: Date) => string;

/** The hour's start, ms since 1970. */
export const at = (hour: WeatherHour): number => hour.timeMs ?? 0;

/** What falls in an hour or on a day whose own symbol may be a dry one. */
const wetWord = (symbol: string, celsius: number): string => falls(symbol) ?? (celsius <= 0 ? "Snow" : "Rain");

/** The next rain or snow of the coming 12 hours: "Drizzle from 02:00", "Rain until 04:00". */
export function nextRain(view: WeatherView, now: number, time: Time): string {
  const ahead = view.hours.filter((hour) => at(hour) + HOUR > now && at(hour) < now + 12 * HOUR);
  const first = ahead.findIndex(isWet);
  const start = ahead[first];
  if (!start) return allKnown(ahead) ? "No rain in 12 hours" : "Rain not known";
  const word = wetWord(start.symbol, start.temperature ?? 1);
  if (at(start) > now) return `${word} from ${time(new Date(at(start)))}`;
  const dry = ahead.slice(first).find((hour) => !isWet(hour));
  // An old forecast may end before the 12 hours do.
  const left = Math.min(12, ahead.length);
  return dry ? `${word} until ${time(new Date(at(dry)))}` : `${word} for ${String(left)} ${plural(left, "hour")}`;
}

export interface Rain {
  /** One bar an hour, 0 to 1. */
  bars: number[];
  /** The bar to mark, -1 for none. */
  peak: number;
  label: string;
  words: string;
}

/** A dry night should look dry: a bar is full at this chance or this much rain, or more. */
const FULL_CHANCE = 40;
const FULL_MM = 1;

/** The chance of rain hour by hour. Where MET gives no chance, how much falls. */
export function rainBars(hours: readonly WeatherHour[], time: Time, locale: string): Rain {
  const given = hours.some((hour) => typeof hour.chance === "number");
  const values = hours.map((hour) => (given ? hour.chance : hour.rainMm) ?? 0);
  const most = Math.max(0, ...values);
  if (!hours.some((hour) => typeof hour.chance === "number" || typeof hour.rainMm === "number"))
    return { bars: values, peak: -1, label: "Rain", words: "MET has no figures" };
  const full = Math.max(most, given ? FULL_CHANCE : FULL_MM);
  const label = given ? "Rain chance" : "Rain";
  const bars = values.map((value) => value / full);
  const peak = values.indexOf(most);
  const hour = hours[peak];
  if (!hour || most <= 0) return { bars, peak: -1, label, words: "None expected" };
  if (given && most < 10) return { bars, peak: -1, label, words: "Stays under 10%" };
  const when = time(new Date(at(hour)));
  const words = given
    ? `Peaks at ${String(Math.round(most))}% around ${when}`
    : `Up to ${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(most)} mm around ${when}`;
  return { bars, peak, label, words };
}

/** Today and the days after it that MET covers. */
export function week(view: WeatherView, now: number, count: number): DayRange[] {
  const first = today(view, now);
  const rest = days(view, now, count - 1);
  return first ? [first, ...rest] : rest;
}

/**
 * The first of `ahead` that is likelier wet than dry: "Rain Tuesday, 60%".
 * Where MET gives no chance, the first with rain in it.
 */
export function wetDay(ahead: readonly DayRange[], now: number, weekday: Time): string {
  const wet = ahead.find((day) => (day.chance === null ? day.wet !== null : day.chance >= 50));
  if (!wet && !ahead.every((day) => day.known || day.chance !== null)) return "Rain not known";
  if (!wet) return ahead.length > 1 ? `No rain in ${String(ahead.length)} days` : "No rain today";
  const word = wetWord(wet.chance === null && falls(wet.symbol) === null ? (wet.wet ?? "") : wet.symbol, wet.max);
  const when = wet.start <= now ? "today" : weekday(new Date(wet.start));
  return wet.chance === null ? `${word} ${when}` : `${word} ${when}, ${String(Math.round(wet.chance))}%`;
}

export interface Level {
  word: "Low" | "Moderate" | "High" | "Very high" | "Extreme";
  tone: "up" | "warn" | "down";
  /** The World Health Organization's advice for it, in short. */
  advice: string;
}

/** The UV index' levels, as the World Health Organization names them. */
export function level(uv: number): Level {
  const index = Math.round(uv);
  if (index < 3) return { word: "Low", tone: "up", advice: "No protection needed" };
  if (index < 6) return { word: "Moderate", tone: "warn", advice: "Wear a hat and sunscreen" };
  if (index < 8) return { word: "High", tone: "down", advice: "Seek shade around midday" };
  if (index < 11) return { word: "Very high", tone: "down", advice: "Stay in the shade at midday" };
  return { word: "Extreme", tone: "down", advice: "Avoid the sun at midday" };
}

/** Where an index sits on the gauge: which of its three parts, and how far along it. */
export function onGauge(uv: number): { part: 0 | 1 | 2; share: number } {
  if (uv < 3) return { part: 0, share: Math.max(0, uv) / 3 };
  if (uv < 6) return { part: 1, share: (uv - 3) / 3 };
  return { part: 2, share: Math.min(1, (uv - 6) / 5) };
}

export interface UvDay {
  /** "Today", "Tomorrow", or the weekday. */
  name: string;
  peak: number;
  peakMs: number;
  /** Nine hours around the peak, or from now on. */
  hours: { ms: number; uv: number }[];
  /** The hours at 3 or more, when protection is advised. */
  strong: { from: number; to: number } | null;
}

/**
 * The next stretch of daylight: today's while there is sun to come, or
 * else tomorrow's. Days are the sun's at that longitude, not the PC's, so
 * a city on the other side of the world gets one whole day.
 */
export function uvDay(view: WeatherView, now: number, longitude: number, weekday: Time): UvDay | null {
  const solar = (ms: number) => ms / HOUR + longitude / 15;
  const dayOf = (ms: number) => Math.floor(solar(ms) / 24);
  const fromNoon = (ms: number) => Math.abs((((solar(ms) % 24) + 24) % 24) - 12);
  const known = view.hours.flatMap((hour) =>
    typeof hour.uv === "number" && at(hour) + HOUR > now ? [{ ms: at(hour), uv: hour.uv }] : [],
  );
  const first = dayOf(now);
  const pick = (day: number) => known.filter(({ ms }) => dayOf(ms) === day);
  const rest = pick(first);
  const hours = rest.some(({ uv }) => Math.round(uv) >= 1) ? rest : pick(first + 1);
  const top = [...hours].sort((a, b) => b.uv - a.uv || fromNoon(a.ms) - fromNoon(b.ms))[0];
  if (!top) return null;
  const start = Math.max(0, Math.min(hours.indexOf(top) - 4, hours.length - 9));
  const strong = hours.filter(({ uv }) => Math.round(uv) >= 3);
  const midnight = new Date(now);
  midnight.setHours(0, 0, 0, 0);
  const gone = Math.round((new Date(top.ms).setHours(0, 0, 0, 0) - midnight.getTime()) / (24 * HOUR));
  return {
    name: gone <= 0 ? "Today" : gone === 1 ? "Tomorrow" : weekday(new Date(top.ms)),
    peak: Math.round(top.uv),
    peakMs: top.ms,
    hours: hours.slice(start, start + 9),
    strong: strong[0] ? { from: strong[0].ms, to: (strong[strong.length - 1]?.ms ?? 0) + HOUR } : null,
  };
}

const POINTS = [
  ["N", "north"],
  ["NE", "northeast"],
  ["E", "east"],
  ["SE", "southeast"],
  ["S", "south"],
  ["SW", "southwest"],
  ["W", "west"],
  ["NW", "northwest"],
] as const;

/** Where the wind comes from, of eight points: "NW" and "northwest". */
export function compass(degrees: number): { short: string; long: string } {
  const [short, long] = POINTS[(((Math.round(degrees / 45) % 8) + 8) % 8) as 0];
  return { short, long };
}

/** The Beaufort scale's upper ends, m/s, and its words. */
const BEAUFORT: readonly (readonly [number, string])[] = [
  [0.5, "Calm"],
  [1.6, "Light air"],
  [3.4, "Light breeze"],
  [5.5, "Gentle breeze"],
  [8, "Moderate breeze"],
  [10.8, "Fresh breeze"],
  [13.9, "Strong breeze"],
  [17.2, "Near gale"],
  [20.8, "Gale"],
  [24.5, "Strong gale"],
  [28.5, "Storm"],
  [32.7, "Violent storm"],
];

export function beaufort(wind: number): string {
  return BEAUFORT.find(([below]) => wind < below)?.[1] ?? "Hurricane";
}

/** A wind in m/s as a whole number in the user's unit. */
export function pace(wind: number, mph: boolean): number {
  return Math.round(wind * (mph ? 2.236_94 : 3.6));
}

export const paceUnit = (mph: boolean): string => (mph ? "mph" : "km/h");

/** The strongest wind of the PC's day `ahead` days from now, m/s. */
export function strongest(view: WeatherView, now: number, ahead: number): number | null {
  const start = new Date(now);
  start.setHours(0, 0, 0, 0);
  start.setDate(start.getDate() + ahead);
  const from = start.getTime();
  start.setDate(start.getDate() + 1);
  const winds = view.hours.flatMap((hour) =>
    at(hour) + HOUR > now && at(hour) >= from && at(hour) < start.getTime() && typeof hour.wind === "number"
      ? [hour.wind]
      : [],
  );
  return winds.length > 0 ? Math.max(...winds) : null;
}

const KEPT = /^kaleo\.(?:weather|online)\.(\d+)$/;

/**
 * The city of a widget that hasn't had one picked: the one the oldest of
 * the user's other weather widgets shows, so it is asked for once. Null while
 * none has one.
 */
export function sharedPlace(): Place | null {
  try {
    let found: { id: number; place: Place } | null = null;
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index) ?? "";
      const id = Number(KEPT.exec(key)?.[1] ?? NaN);
      if (Number.isNaN(id) || (found && found.id < id)) continue;
      const kept: unknown = JSON.parse(window.localStorage.getItem(key) ?? "null");
      if (isPlace(kept)) found = { id, place: kept };
    }
    return found?.place ?? null;
  } catch {
    return null;
  }
}
