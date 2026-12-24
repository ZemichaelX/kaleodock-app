// Public holidays by region (Figma 199:1050), from a list in the app
// (scripts/gen-holidays.py). It is loaded when a Holidays widget first needs it.
import { useEffect, useState } from "react";
import { fold } from "../../language/fold";
import type { Choice } from "./Picker";
import type { Store } from "./store";
import { midnight } from "./when";

/** A holiday and its days: "1225" every year, or each year's from the first, split by "," and in a year by "/". */
type Row = readonly [name: string, dates: string];

export interface HolidayTable {
  first: number;
  last: number;
  regions: Readonly<Record<string, readonly Row[]>>;
}

export interface Holiday {
  name: string;
  /** Its start, in the PC's time zone. */
  at: number;
}

/** The region a widget was set to, or null for the one Windows is set to. */
export const regionStore: Store<string | null> = {
  prefix: "kd.holidays",
  fresh: () => null,
  read: (value) => (typeof value === "string" && /^[A-Z]{2}$/.test(value) ? value : null),
};

/** "US" for "en-US"; null for a format that names no country. */
export function regionOf(locale: string): string | null {
  try {
    return new Intl.Locale(locale).maximize().region ?? null;
  } catch {
    return null;
  }
}

const names = new Intl.DisplayNames(["en"], { type: "region" });

export function regionName(region: string): string {
  try {
    return names.of(region) ?? region;
  } catch {
    return region;
  }
}

/** The next `count` holidays from today on, soonest first. */
export function comingHolidays(table: HolidayTable, region: string, now: number, count: number): Holiday[] {
  const rows = table.regions[region] ?? [];
  const today = midnight(now);
  const year = new Date(now).getFullYear();
  const coming: Holiday[] = [];
  for (let of = year; of <= table.last && coming.length < count; of += 1) {
    const found: Holiday[] = [];
    for (const [name, dates] of rows) {
      const years = dates.split(",");
      const days = years.length === 1 ? dates : (years[of - table.first] ?? "");
      for (const day of days.split("/")) {
        if (day === "") continue;
        const at = new Date(of, Number(day.slice(0, 2)) - 1, Number(day.slice(2))).getTime();
        if (at >= today) found.push({ name, at });
      }
    }
    coming.push(...found.sort((one, other) => one.at - other.at));
  }
  return coming.slice(0, count);
}

/** Regions with a list, for Picker. */
export function regionChoices(table: HolidayTable | null, query: string): Choice<string>[] {
  const asked = fold(query);
  const all = Object.keys(table?.regions ?? {}).map((region) => ({ key: region, name: regionName(region), detail: region, value: region }));
  return all
    .filter(({ name, key }) => fold(name).includes(asked) || key.toLowerCase() === asked)
    .sort((one, other) => rank(one.name, asked) - rank(other.name, asked) || one.name.localeCompare(other.name));
}

const rank = (name: string, asked: string) => (fold(name).startsWith(asked) ? 0 : 1);

let loading: Promise<HolidayTable> | undefined;

export function loadHolidays(): Promise<HolidayTable> {
  loading ??= import("./holidays.json").then((file) => file.default as unknown as HolidayTable);
  return loading;
}

/** The list, or null until it is loaded. */
export function useHolidays(fixed: HolidayTable | undefined): HolidayTable | null {
  const [table, setTable] = useState<HolidayTable | null>(null);
  useEffect(() => {
    if (fixed) return undefined;
    let live = true;
    void loadHolidays().then((loaded) => {
      if (live) setTable(loaded);
    });
    return () => {
      live = false;
    };
  }, [fixed]);
  return fixed ?? table;
}

/** "today", "tomorrow", "in 20 days". */
export function inDays(days: number): string {
  return days === 0 ? "today" : days === 1 ? "tomorrow" : `in ${String(days)} days`;
}
