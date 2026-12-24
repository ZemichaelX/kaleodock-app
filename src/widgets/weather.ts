// The Weather widget's reading of MET Norway's forecast (Figma 62:897):
// the sky in words and a Kitset icon, the hours ahead, the days ahead and
// the next rain. Times show in the PC's clock; temperatures in °C, or °F
// where the region measures in US units.

import type { IconName } from "../design/icons";
import type {
  CalendarView,
  WeatherBlock,
  WeatherHour,
  WeatherView,
} from "../ipc/bindings";
import { shortTimeFormatter } from "../tray/clock";

export interface Place {
  name: string;
  latitude: number;
  longitude: number;
}

/**
 * A forecast's hours: "22:00", or "10 PM" on a 12-hour clock, where six times
 * "10:00 PM" in a row touch. Minutes stay where a time zone has them.
 */
export function hourFormatter({
  locale,
  hour12,
}: Pick<CalendarView, "locale" | "hour12">): (date: Date) => string {
  const time = shortTimeFormatter({ locale, hour12, seconds: false });
  return (date) =>
    hour12 && date.getMinutes() === 0
      ? time(date).replace(/[:.]00(?!\d)/, "")
      : time(date);
}

/** Figma's default. */
export const NEW_YORK: Place = {
  name: "New York",
  latitude: 40.7143,
  longitude: -74.006,
};

const HOUR = 3_600_000;

/** What stands in for a sky in a word MET hasn't used before: no clear one. */
const UNKNOWN = "Sky not known";

/** MET's symbol code, like `lightrainshowers_night`, as an icon and words. */
export function sky(symbol: string): { icon: IconName; words: string } {
  const [kind = "", time = "day"] = symbol.split("_");
  const night = time === "night" || time === "polartwilight";
  if (kind.includes("thunder"))
    return { icon: "cloud-lightning", words: "Thunder" };
  if (kind.includes("snow"))
    return {
      icon: "cloud-snow",
      words: kind.includes("showers") ? "Snow showers" : "Snow",
    };
  if (kind.includes("sleet")) return { icon: "cloud-snow", words: "Sleet" };
  if (kind.startsWith("light") && kind.includes("rain")) {
    return {
      icon: "cloud-drizzle",
      words: kind.includes("showers") ? "Light showers" : "Light rain",
    };
  }
  if (kind.includes("rainshowers"))
    return { icon: night ? "cloud-rain" : "cloud-sun-rain", words: "Showers" };
  if (kind.includes("rain"))
    return {
      icon: "cloud-rain",
      words: kind.startsWith("heavy") ? "Heavy rain" : "Rain",
    };
  if (kind === "fog") return { icon: "cloud-fog", words: "Fog" };
  if (kind === "cloudy") return { icon: "cloud", words: "Cloudy" };
  if (kind === "partlycloudy")
    return { icon: night ? "cloud-moon" : "cloud-sun", words: "Partly cloudy" };
  if (kind === "fair")
    return { icon: night ? "cloud-moon" : "cloud-sun", words: "Mostly clear" };
  if (kind === "clearsky")
    return { icon: night ? "moon" : "sun", words: "Clear" };
  return { icon: "temperature", words: UNKNOWN };
}

/** What falls, in one word, or null when the symbol is a dry one. */
export function falls(symbol: string): string | null {
  if (symbol.includes("thunder")) return "Thunder";
  if (symbol.includes("snow")) return "Snow";
  if (symbol.includes("sleet")) return "Sleet";
  if (!symbol.includes("rain")) return null;
  if (symbol.startsWith("light")) return "Drizzle";
  return symbol.includes("showers") ? "Showers" : "Rain";
}

/** Whether something falls in the hour: how much, or the sky's word for it where MET gives no amount. */
export const isWet = (hour: WeatherHour): boolean =>
  typeof hour.rainMm === "number" ? hour.rainMm > 0 : falls(hour.symbol) !== null;

/** Whether MET says of the hour, in either way, that it is wet or dry. */
const saysRain = (hour: WeatherHour): boolean => typeof hour.rainMm === "number" || sky(hour.symbol).words !== UNKNOWN;

/** Whether `ahead`, the coming 12 hours, is whole enough to call them dry. */
export const allKnown = (ahead: readonly WeatherHour[]): boolean => ahead.length >= 11 && ahead.every(saysRain);

/** "64°": a whole number in the user's unit. */
export function degrees(celsius: number, fahrenheit: boolean): string {
  const value = Math.round(fahrenheit ? (celsius * 9) / 5 + 32 : celsius);
  return `${String(Object.is(value, -0) ? 0 : value)}°`;
}

/** The hour `now` falls in, or the one after it. A later one says nothing about now. */
export function current(view: WeatherView, now: number): WeatherHour | null {
  return (
    view.hours.find((hour) => (hour.timeMs ?? 0) + HOUR > now && (hour.timeMs ?? 0) < now + 2 * HOUR) ?? null
  );
}

/** The next `count` hours after the current one. */
export function upcoming(
  view: WeatherView,
  now: number,
  count: number,
): WeatherHour[] {
  return view.hours.filter((hour) => (hour.timeMs ?? 0) > now).slice(0, count);
}

export interface DayRange {
  start: number;
  min: number;
  max: number;
  symbol: string;
  chance: number | null;
  /** What falls in the hours MET says it of; null when it says it of none. */
  rainMm: number | null;
  /** The first sky something falls from; null for a dry day. */
  wet: string | null;
  /** Whether MET says of each part of it that it is wet or dry. */
  known: boolean;
}

function startOfDay(ms: number, days = 0): number {
  const date = new Date(ms);
  date.setHours(0, 0, 0, 0);
  date.setDate(date.getDate() + days);
  return date.getTime();
}

/** The lowest and highest from `from` to `to`, the sky at midday, the most chance of rain. */
export function range(
  view: WeatherView,
  from: number,
  to: number,
): DayRange | null {
  const inside = (ms: number | null) => (ms ?? 0) >= from && (ms ?? 0) < to;
  const hours: WeatherHour[] = view.hours.filter((hour) => inside(hour.timeMs));
  const blocks: WeatherBlock[] = view.blocks.filter((block) =>
    inside(block.timeMs),
  );
  const temps = [
    ...hours.map((hour) => hour.temperature ?? 0),
    ...blocks.flatMap((block) => [block.min ?? 0, block.max ?? 0]),
  ];
  if (temps.length === 0) return null;
  const noon = from + 12 * HOUR;
  const skies = [
    ...hours.map((hour) => ({ at: hour.timeMs ?? 0, symbol: hour.symbol })),
    ...blocks.map((block) => ({
      at: (block.timeMs ?? 0) + 3 * HOUR,
      symbol: block.symbol,
    })),
  ].sort((a, b) => Math.abs(a.at - noon) - Math.abs(b.at - noon));
  const chances = [
    ...hours.map((hour) => hour.chance),
    ...blocks.map((block) => block.chance),
  ].filter((chance): chance is number => typeof chance === "number");
  const amounts = hours
    .map((hour) => hour.rainMm)
    .filter((rain): rain is number => typeof rain === "number");
  // A dry sky over a wet hour: it still rains.
  const wet =
    hours.find((hour) => isWet(hour) && falls(hour.symbol) !== null)?.symbol ??
    blocks.find((block) => falls(block.symbol) !== null)?.symbol ??
    hours.find(isWet)?.symbol ??
    null;
  return {
    start: from,
    min: Math.min(...temps),
    max: Math.max(...temps),
    symbol: skies[0]?.symbol ?? "",
    chance: chances.length > 0 ? Math.max(...chances) : null,
    rainMm: amounts.length > 0 ? amounts.reduce((sum, rain) => sum + rain, 0) : null,
    wet,
    known: hours.every(saysRain) && blocks.every((block) => typeof block.chance === "number" || sky(block.symbol).words !== UNKNOWN),
  };
}

/** What is left of today. */
export function today(view: WeatherView, now: number): DayRange | null {
  return range(view, startOfDay(now), startOfDay(now, 1));
}

/** The `count` days after today that MET covers. */
export function days(
  view: WeatherView,
  now: number,
  count: number,
): DayRange[] {
  const found: DayRange[] = [];
  for (let day = 1; day <= count; day += 1) {
    const one = range(view, startOfDay(now, day), startOfDay(now, day + 1));
    if (one) found.push(one);
  }
  return found;
}

/** The next spell of rain in the coming 12 hours, in words. */
export function rainLine(
  view: WeatherView,
  now: number,
  time: (date: Date) => string,
): string {
  const ahead = view.hours.filter(
    (hour) =>
      (hour.timeMs ?? 0) + HOUR > now && (hour.timeMs ?? 0) < now + 12 * HOUR,
  );
  const first = ahead.findIndex(isWet);
  const start = ahead[first];
  if (!start) return allKnown(ahead) ? "No rain in the next 12 hours" : "Rain not known";
  let last = first;
  for (let next = ahead[last + 1]; next && isWet(next); next = ahead[last + 1]) last += 1;
  const spell = ahead.slice(first, last + 1);
  const end = (spell[spell.length - 1]?.timeMs ?? 0) + HOUR;
  const peak = spell.reduce(
    (best, hour) => ((hour.chance ?? 0) > (best.chance ?? 0) ? hour : best),
    start,
  );
  const words = falls(peak.symbol) === null ? "Rain" : sky(peak.symbol).words;
  const span = `${words} ${time(new Date(start.timeMs ?? 0))} to ${time(new Date(end))}`;
  return typeof peak.chance === "number"
    ? `${span}, ${String(Math.round(peak.chance))}% at ${time(new Date(peak.timeMs ?? 0))}`
    : span;
}

const KEY = "kaleo.weather.";

/** Told in this window when a widget's city changes; other windows get `storage`. */
export const PLACE_CHANGED = "kaleo-place";

export function isPlace(value: unknown): value is Place {
  if (typeof value !== "object" || value === null) return false;
  const place = value as Record<string, unknown>;
  return (
    typeof place.name === "string" &&
    typeof place.latitude === "number" &&
    typeof place.longitude === "number" &&
    Math.abs(place.latitude) <= 90 &&
    Math.abs(place.longitude) <= 180
  );
}

export function loadPlace(id: number): Place {
  try {
    const parsed: unknown = JSON.parse(
      window.localStorage.getItem(KEY + String(id)) ?? "null",
    );
    return isPlace(parsed) ? parsed : NEW_YORK;
  } catch {
    return NEW_YORK;
  }
}

export function savePlace(id: number, place: Place): void {
  try {
    window.localStorage.setItem(KEY + String(id), JSON.stringify(place));
  } catch {
    // Storage full or off: the widget shows the city until it restarts.
  }
  window.dispatchEvent(new Event(PLACE_CHANGED));
}

/** Forgets the cities of widgets that are gone. */
export function prune(ids: readonly number[]): void {
  try {
    const keep = new Set(ids.map((id) => KEY + String(id)));
    for (let at = window.localStorage.length - 1; at >= 0; at -= 1) {
      const key = window.localStorage.key(at);
      if (key?.startsWith(KEY) && !keep.has(key))
        window.localStorage.removeItem(key);
    }
  } catch {
    // Storage off: nothing kept to forget.
  }
}
