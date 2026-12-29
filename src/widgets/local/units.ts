// The Unit converter's units and state (Figma 103:2869). All of it is
// arithmetic on the PC.
import type { Marks } from "./calc";
import { evaluate } from "./calc";
import type { Store } from "./store";

export type Measure = "length" | "weight" | "temperature";
type System = "metric" | "imperial";

export interface Unit {
  key: string;
  symbol: string;
  one: string;
  many: string;
  /** As a label: "inches", "Celsius". */
  label: string;
  system: System;
  /** How many of the measure's base unit (metre, gram, kelvin) one is, and where its zero sits. */
  scale: number;
  zero: number;
}

const unit = (key: string, one: string, many: string, system: System, scale: number, symbol = key, zero = 0): Unit => ({
  key,
  symbol,
  one,
  many,
  label: zero === 0 && key !== "k" ? many : many.replace("degrees ", ""),
  system,
  scale,
  zero,
});

export const UNITS: Readonly<Record<Measure, readonly [Unit, ...Unit[]]>> = {
  length: [
    unit("mm", "millimetre", "millimetres", "metric", 0.001),
    unit("cm", "centimetre", "centimetres", "metric", 0.01),
    unit("m", "metre", "metres", "metric", 1),
    unit("km", "kilometre", "kilometres", "metric", 1000),
    unit("in", "inch", "inches", "imperial", 0.0254),
    unit("ft", "foot", "feet", "imperial", 0.3048),
    unit("yd", "yard", "yards", "imperial", 0.9144),
    unit("mi", "mile", "miles", "imperial", 1609.344),
  ],
  weight: [
    unit("mg", "milligram", "milligrams", "metric", 0.001),
    unit("g", "gram", "grams", "metric", 1),
    unit("kg", "kilogram", "kilograms", "metric", 1000),
    unit("t", "tonne", "tonnes", "metric", 1_000_000),
    unit("oz", "ounce", "ounces", "imperial", 28.349523125),
    unit("lb", "pound", "pounds", "imperial", 453.59237),
    unit("st", "stone", "stone", "imperial", 6350.29318),
  ],
  temperature: [
    unit("c", "degree Celsius", "degrees Celsius", "metric", 1, "°C", 273.15),
    unit("f", "degree Fahrenheit", "degrees Fahrenheit", "imperial", 5 / 9, "°F", 459.67),
    unit("k", "kelvin", "kelvins", "metric", 1, "K"),
  ],
};

export const MEASURES: readonly { key: Measure; name: string; short: string }[] = [
  { key: "length", name: "Length", short: "Length" },
  { key: "weight", name: "Weight", short: "Weight" },
  { key: "temperature", name: "Temperature", short: "Temp" },
];

export interface Conversion {
  measure: Measure;
  from: string;
  to: string;
  /** What was typed: a number or a sum. */
  text: string;
}

export interface Converter {
  measure: Measure;
  /** What each measure was last set to. */
  set: Readonly<Record<Measure, Omit<Conversion, "measure">>>;
  /** Newest first. */
  recent: readonly Conversion[];
}

export const MOST_RECENT = 3;

export function unitOf(measure: Measure, key: string): Unit {
  const units = UNITS[measure];
  return units.find((one) => one.key === key) ?? units[0];
}

export function convert(value: number, from: Unit, to: Unit): number {
  if (from.key === to.key) return value;
  // Celsius and kelvin count from 0 at their own zero; Fahrenheit adds 459.67 before scaling.
  return Number((((value + from.zero) * from.scale) / to.scale - to.zero).toPrecision(12));
}

/** Six digits, more only for a whole number that needs them. */
export function amount(value: number, locales: string[]): string {
  const size = Math.abs(value);
  if (size !== 0 && (size >= 1e12 || size < 1e-6)) {
    return new Intl.NumberFormat(locales, { notation: "scientific", maximumSignificantDigits: 4 }).format(value);
  }
  const whole = size < 1 ? 1 : Math.floor(Math.log10(size)) + 1;
  return new Intl.NumberFormat(locales, { maximumSignificantDigits: Math.max(6, whole) }).format(value);
}

const words = (value: number, one: Unit, locales: string[]) => `${amount(value, locales)} ${value === 1 ? one.one : one.many}`;

/** The same amount in the units that read best beside the two shown: 1 foot, 0.3048 metres. */
export function others(value: number, from: Unit, to: Unit, measure: Measure): { unit: Unit; value: number }[] {
  const best = (system: System) =>
    UNITS[measure]
      .filter((one) => one.system === system && one.key !== from.key && one.key !== to.key)
      .map((one) => ({ unit: one, value: convert(value, from, one) }))
      .sort((a, b) => far(a.value) - far(b.value))
      .at(0);
  const found = [best("imperial"), best("metric")];
  return found.filter((one) => one !== undefined);
}

const far = (value: number) => (value === 0 ? Infinity : Math.abs(Math.log10(Math.abs(value))));

/** "12 inches is 1 foot, or 0.3048 metres"; `short` leaves out the start and shortens the end: "1 foot, or 0.3048 m". */
export function fact(value: number, from: Unit, to: Unit, measure: Measure, locales: string[], short: boolean): string {
  const [first, second] = others(value, from, to, measure);
  if (!first || value === 0) return "";
  const start = short ? "" : `${words(value, from, locales)} is `;
  const end = second ? `, or ${short ? `${amount(second.value, locales)} ${second.unit.symbol}` : words(second.value, second.unit, locales)}` : "";
  return `${start}${words(first.value, first.unit, locales)}${end}`;
}

const FRESH: Converter = {
  measure: "length",
  set: {
    length: { from: "in", to: "cm", text: "12" },
    weight: { from: "lb", to: "kg", text: "1" },
    temperature: { from: "f", to: "c", text: "70" },
  },
  recent: [],
};

function conversion(value: unknown, measure: Measure): Omit<Conversion, "measure"> | null {
  if (typeof value !== "object" || value === null) return null;
  const { from, to, text } = value as Record<string, unknown>;
  const has = (key: unknown) => UNITS[measure].some((one) => one.key === key);
  return typeof from === "string" && typeof to === "string" && typeof text === "string" && has(from) && has(to) ? { from, to, text } : null;
}

const isMeasure = (value: unknown): value is Measure => MEASURES.some((one) => one.key === value);

export const converterStore: Store<Converter> = {
  prefix: "kd.converter",
  fresh: () => FRESH,
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { measure, set, recent } = value as Record<string, unknown>;
    if (!isMeasure(measure) || typeof set !== "object" || set === null) return null;
    const kept = set as Record<string, unknown>;
    const one = (key: Measure) => conversion(kept[key], key) ?? FRESH.set[key];
    return {
      measure,
      set: { length: one("length"), weight: one("weight"), temperature: one("temperature") },
      recent: (Array.isArray(recent) ? (recent as unknown[]) : [])
        .flatMap((item) => {
          const of = (item as Record<string, unknown> | null)?.measure;
          const read = isMeasure(of) ? conversion(item, of) : null;
          return read && isMeasure(of) ? [{ measure: of, ...read }] : [];
        })
        .slice(0, MOST_RECENT),
    };
  },
};

/** The number typed, or null while it can't be read. A sum works too. */
export function typed(text: string, marks: Marks): number | null {
  return evaluate(text, marks);
}

export function edit(was: Converter, change: Partial<Omit<Conversion, "measure">>): Converter {
  return { ...was, set: { ...was.set, [was.measure]: { ...was.set[was.measure], ...change } } };
}

/** The next unit of the measure, skipping the one on the other side. */
export function step(was: Converter, side: "from" | "to"): Converter {
  const now = was.set[was.measure];
  const units = UNITS[was.measure].filter((one) => one.key !== now[side === "from" ? "to" : "from"]);
  const at = units.findIndex((one) => one.key === now[side]);
  const next = units[(at + 1) % units.length];
  return next ? edit(was, { [side]: next.key }) : was;
}

/** The two units change places; the number typed stays. */
export function swap(was: Converter): Converter {
  const { from, to } = was.set[was.measure];
  return edit(was, { from: to, to: from });
}

/** Puts the conversion on show at the top of Recent. */
export function remember(was: Converter, marks: Marks): Converter {
  const now: Conversion = { measure: was.measure, ...was.set[was.measure] };
  if (typed(now.text, marks) === null) return was;
  const same = (one: Conversion) => one.measure === now.measure && one.from === now.from && one.to === now.to && one.text === now.text;
  if (was.recent[0] && same(was.recent[0])) return was;
  return { ...was, recent: [now, ...was.recent.filter((one) => !same(one))].slice(0, MOST_RECENT) };
}
