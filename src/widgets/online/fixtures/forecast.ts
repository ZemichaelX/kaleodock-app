// MET Norway's forecast as the command sends it, with Figma's figures: a
// New York evening with drizzle on the way, for the tests and the design
// shots. Times are laid out on the PC's own days.
import type { WeatherHour, WeatherView } from "../../../ipc/bindings";

const HOUR = 3_600_000;
const celsius = (fahrenheit: number) => ((fahrenheit - 32) * 5) / 9;

const midnight = (days: number) => new Date(2026, 11, 19 + days).getTime();

/** Saturday 19 December 2026, 21:10 on the PC's clock. */
export const FORECAST_NOW = midnight(0) + 21 * HOUR + 10 * 60_000;

/** From 21:00: °F and the chance of rain. */
const NIGHT: readonly (readonly [number, number])[] = [
  [64, 5],
  [62, 10],
  [60, 20],
  [59, 30],
  [57, 40],
  [56, 50],
  [55, 60],
  [55, 50],
  [54, 30],
  [54, 20],
  [56, 10],
  [57, 10],
  [59, 5],
];

/** The UV index from 08:00, tomorrow and the day after. */
const SUN = [0.1, 0.9, 1.1, 1.7, 2.1, 1.8, 0.9, 0.2, 0.1];

function hour(index: number): WeatherHour {
  const timeMs = midnight(0) + (21 + index) * HOUR;
  const clock = (21 + index) % 24;
  const [warm, chance] = NIGHT[index] ?? [59 + 7 * Math.sin(((clock - 9) / 24) * 2 * Math.PI), index < 27 ? 5 : 20];
  const dark = clock < 7 || clock > 16;
  const wet = index === 5 || index === 6 || index === 7;
  const windy = index > 11 && index < 20;
  return {
    timeMs,
    temperature: celsius(warm),
    feels: celsius(warm - 3),
    symbol: wet ? "lightrain" : `partlycloudy_${dark ? "night" : "day"}`,
    rainMm: wet ? 0.3 : 0,
    chance,
    wind: windy ? 5.4 : 3.6,
    gust: windy ? 9 : 6.7,
    windFrom: 315,
    uv: SUN[clock - 8] ?? 0,
  };
}

/** The days past MET's hours: lowest and highest in °F, the sky, the chance of rain. */
const LATER = [
  [49, 58, "cloudy", 20],
  [45, 54, "rainshowers_day", 60],
  [43, 51, "clearsky_day", 0],
  [44, 52, "clearsky_day", 0],
] as const;

export const forecast: WeatherView = {
  fahrenheit: true,
  mph: true,
  updatedMs: FORECAST_NOW,
  hours: Array.from({ length: 27 }, (_, index) => hour(index)),
  blocks: LATER.flatMap(([min, max, symbol, chance], day) =>
    [0, 6, 12, 18].map((from) => ({
      timeMs: midnight(2 + day) + from * HOUR,
      min: celsius(min),
      max: celsius(max),
      symbol,
      chance,
    })),
  ),
};
