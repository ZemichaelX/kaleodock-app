// The currency widgets' sums, from the European Central Bank's reference
// rates (crates/core/src/online/rates.rs): how many of each currency a euro
// buys. Every other pair is worked out from two of them.
import type { CurrencyRates as Rates } from "../../ipc/bindings";
import type { Reading } from "./core";
import { dates } from "../../zone/dates";
import { letters } from "../local/figure";

export interface MoneyCore {
  rates: () => Promise<RatesReading>;
  backOnline: () => Promise<unknown>;
  /** Opens a web page in the browser. */
  open: (url: string) => void;
}

export type RatesReading = Reading<Rates>;

/** What a currency widget keeps: the amount as typed, and its currencies. */
export interface Money {
  text: string;
  from: string;
  to: readonly string[];
}

const DAY = 86_400_000;
const EURO = "EUR";
/** How many currencies L lists beside the one asked about. */
const LISTED = 5;
/** The order a new widget lists them in. */
const COMMON = ["USD", "EUR", "GBP", "JPY", "CAD", "CHF", "AUD"];

/** Regions whose currency isn't the dollar and is one of the ECB's. */
const REGIONS: Readonly<Record<string, string>> = {
  AT: "EUR", BE: "EUR", BG: "EUR", CY: "EUR", DE: "EUR", EE: "EUR", ES: "EUR", FI: "EUR", FR: "EUR", GR: "EUR",
  HR: "EUR", IE: "EUR", IT: "EUR", LT: "EUR", LU: "EUR", LV: "EUR", MT: "EUR", NL: "EUR", PT: "EUR", SI: "EUR",
  SK: "EUR", AU: "AUD", BR: "BRL", CA: "CAD", CH: "CHF", LI: "CHF", CN: "CNY", CZ: "CZK", DK: "DKK", GB: "GBP",
  HK: "HKD", HU: "HUF", ID: "IDR", IL: "ILS", IN: "INR", IS: "ISK", JP: "JPY", KR: "KRW", MX: "MXN", MY: "MYR",
  NO: "NOK", NZ: "NZD", PH: "PHP", PL: "PLN", RO: "RON", SE: "SEK", SG: "SGD", TH: "THB", TR: "TRY", ZA: "ZAR",
};

/** What a new widget shows: the user's own currency beside the common ones. */
export function firstMoney(locale: string): Money {
  let region: string | undefined;
  try {
    region = new Intl.Locale(locale).region;
  } catch {
    // Not a locale the page knows: dollars.
  }
  const from = REGIONS[region ?? ""] ?? "USD";
  return { text: "100", from, to: COMMON.filter((code) => code !== from).slice(0, LISTED) };
}

export function isMoney(value: unknown): value is Money {
  const money = value as Partial<Money> | null;
  return (
    typeof money?.text === "string" &&
    typeof money.from === "string" &&
    Array.isArray(money.to) &&
    money.to.length === LISTED &&
    money.to.every((code) => typeof code === "string")
  );
}

/** Every currency there is a rate for, by its code. */
export const codesOf = (rates: Rates): string[] => [EURO, ...rates.currencies.map((one) => one.code)].sort();

/** Puts currencies the ECB no longer quotes out of the list, and others in their place. */
export function settle(money: Money, codes: readonly string[]): Money {
  const all = [money.from, ...money.to];
  if (all.every((code) => codes.includes(code))) return money;
  const spare = [...COMMON, ...codes].filter((code, at, list) => codes.includes(code) && !all.includes(code) && list.indexOf(code) === at);
  const [from = EURO, ...to] = all.map((code) => (codes.includes(code) ? code : (spare.shift() ?? EURO)));
  return { ...money, from, to };
}

/** Puts `code` in a place: 0 is the one asked about. One that is listed already trades places. */
export function put(money: Money, place: number, code: string): Money {
  const all = [money.from, ...money.to];
  const was = all[place] ?? code;
  const [from = code, ...to] = all.map((one, at) => (at === place ? code : one === code ? was : one));
  return { ...money, from, to };
}

const NONE: readonly null[] = [];

function perEuro(rates: Rates, code: string): readonly (number | null)[] {
  if (code === EURO) return rates.days.map(() => 1);
  return rates.currencies.find((one) => one.code === code)?.perEuro ?? NONE;
}

export interface Pair {
  /** How many of the second one of the first buys, on the last day. */
  rate: number;
  /** Against the working day before, in percent; null when there is none. */
  change: number | null;
  /** Each day there is a rate for, oldest first. */
  days: readonly { ms: number; rate: number }[];
}

export const dayMs = (day: string): number => Date.parse(`${day}T00:00:00Z`);

export function pairOf(rates: Rates, from: string, to: string): Pair | null {
  const theirs = perEuro(rates, from);
  const ours = perEuro(rates, to);
  const days = rates.days.flatMap((day, at) => {
    const one = theirs[at] ?? null;
    const two = ours[at] ?? null;
    return one === null || two === null ? [] : [{ ms: dayMs(day), rate: two / one }];
  });
  const last = days.at(-1);
  if (!last) return null;
  return { rate: last.rate, change: moved(days.slice(-2)), days };
}

/** From the first to the last, in percent; null for less than two. */
export function moved(days: Pair["days"]): number | null {
  const first = days[0];
  const last = days.at(-1);
  return first && last && days.length > 1 ? (last.rate / first.rate - 1) * 100 : null;
}

/** The last `count` days of a pair. */
export function lately(pair: Pair, count: number): Pair["days"] {
  const from = (pair.days.at(-1)?.ms ?? 0) - count * DAY;
  return pair.days.filter(({ ms }) => ms >= from);
}

/** "+0.2%", "−0.1%", and which way it went; "0.0%" went nowhere. */
export function percent(change: number, locales: string[]): { words: string; tone: "up" | "down" | undefined } {
  const tenths = Math.round(change * 10);
  const words = new Intl.NumberFormat(locales, { minimumFractionDigits: 1, maximumFractionDigits: 1, signDisplay: "exceptZero" })
    .format(tenths === 0 ? 0 : tenths / 10)
    .replace("-", "−");
  return { words: `${words}%`, tone: tenths > 0 ? "up" : tenths < 0 ? "down" : undefined };
}

function decimals(value: number, places: number, locales: string[]): string {
  return new Intl.NumberFormat(locales, { minimumFractionDigits: places, maximumFractionDigits: places }).format(value);
}

const digits = (value: number, count: number, locales: string[]): string =>
  new Intl.NumberFormat(locales, { maximumSignificantDigits: count }).format(value);

/** One unit's worth: "0.8640", "153.20", "16,712". */
export function rateText(rate: number, locales: string[]): string {
  if (rate < 0.1) return digits(rate, 4, locales);
  return decimals(rate, rate < 10 ? 4 : rate < 10_000 ? 2 : 0, locales);
}

/** The same in a sentence: "0.864", "153.2". */
export const briefRate = (rate: number, locales: string[]): string =>
  rate < 1000 ? digits(rate, 4, locales) : decimals(rate, 0, locales);

/** "1 GBP = 22,554 IDR"; a small rate is said the other way round, "1 EUR = 19,342 IDR", "1 USD = 42.81 TRY". */
export const quoteText = (rate: number, from: string, to: string, locales: string[]): string =>
  rate > 0 && rate < 0.1
    ? `1 ${to} = ${briefRate(1 / rate, locales)} ${from}`
    : `1 ${from} = ${briefRate(rate, locales)} ${to}`;

const whole = (code: string): boolean =>
  new Intl.NumberFormat("en", { style: "currency", currency: code }).resolvedOptions().maximumFractionDigits === 0;

/** An amount of money: "86.40", "15,320", "0.05639"; "17.9T" when it is that much. */
export function amountText(value: number, code: string, locales: string[]): string {
  const size = Math.abs(value);
  if (size >= 1e9) return new Intl.NumberFormat(locales, { notation: "compact", maximumFractionDigits: 1 }).format(value);
  if (size > 0 && size < 1) return digits(value, size < 0.1 ? 2 : 4, locales);
  return decimals(value, size >= 10_000 || (size >= 100 && whole(code)) ? 0 : 2, locales);
}

const names = new Intl.DisplayNames(["en"], { type: "currency" });

/** "US Dollar". */
export const nameOf = (code: string): string => names.of(code) ?? code;

/** The day the rates are of: "Friday" this week, "18 Dec" after that, "18.12." for short where that is long ("18. Dez."). */
export function dayText(rates: Rates, now: number, locales: string[], short: boolean): string {
  const ms = dayMs(rates.days.at(-1) ?? "");
  // A day still to come is another clock's: its date says more.
  const lately = now >= ms && now - ms < 6 * DAY;
  const words = dates(locales, {
    timeZone: "UTC",
    ...(lately ? { weekday: short ? "short" : "long" } : { day: "numeric", month: "short" }),
  }).format(ms);
  if (!short || lately || letters(words) <= 6) return words;
  return dates(locales, { timeZone: "UTC", day: "numeric", month: "numeric" }).format(ms);
}

/**
 * Whose rates and of when: "ECB, Friday", and what keeps newer ones away.
 * The ECB is named whatever happens; S has room for the day alone after it,
 * which says as much: the rates are the day's.
 */
export function asOf(reading: RatesReading, rates: Rates, now: number, locales: string[], short: boolean): string {
  const why = reading.clockWrong
    ? "check clock"
    : { offline: "offline", limited: "on hold", refused: "no answer", changed: "update due" }[reading.health as string];
  const day = dayText(rates, now, locales, short);
  if (short) return `ECB ${day}`;
  return ["ECB", day, why].filter(Boolean).join(", ");
}

/** The whole of it, for the pointer and Narrator. The ECB asks that its rates' home, and that they are free, be told. */
export const SOURCE = "European Central Bank reference rates, for information only. Free at ecb.europa.eu";

/** The ECB's page of these rates. */
export const RATES_PAGE = "https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html";
