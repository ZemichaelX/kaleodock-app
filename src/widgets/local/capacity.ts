// How worn the battery is, for the Battery health widget and its tile.
import { useEffect } from "react";
import { localesOf } from "../../tray/clock";
import type { Capacity, LocalCore } from "./core";
import type { Store } from "./store";
import { load, save } from "./store";
import { useTick } from "./ticker";
import { useRarely } from "./useRarely";
import { MINUTE } from "./when";

const DAY = 24 * 60 * MINUTE;

/** It moves over months; the core keeps its answers longer than this. */
const READ_EVERY = 30 * MINUTE;

/** The health on one day a week over the last year, oldest first: one log for every Battery health widget, on this PC. */
export type BatteryLog = readonly { at: number; health: number }[];

export const batteryLog: Store<BatteryLog> = {
  prefix: "kd.battery",
  fresh: () => [],
  read: (value) =>
    Array.isArray(value)
      ? value.filter((one): one is BatteryLog[number] => {
          const { at, health } = (one ?? {}) as Record<string, unknown>;
          return typeof at === "number" && typeof health === "number";
        })
      : null,
};

/** The log with today's health, unless the last one is less than a week old. */
export function logged(log: BatteryLog, health: number, now: number): BatteryLog {
  const last = log.at(-1);
  if (last && now >= last.at && now - last.at < 7 * DAY) return log;
  return [...log.filter(({ at }) => at <= now && now - at <= 366 * DAY), { at: now, health }];
}

/** `id` is the widget's: the library draws its previews, whose battery is made up, as widget 0. Null until it is read; `battery` is null in a PC without one. */
export function useCapacity(core: Pick<LocalCore, "readCapacity">, id: number, fixed: { battery: Capacity | null } | undefined): { battery: Capacity | null } | null {
  const now = useTick("minute", undefined);
  const read = useRarely(core.readCapacity, undefined, Math.floor(now / READ_EVERY), fixed);
  const health = read?.battery?.health;
  const day = Math.floor(now / DAY);
  useEffect(() => {
    if (fixed !== undefined || health === undefined || id === 0) return;
    const was = load(batteryLog, 0);
    const next = logged(was, health, Date.now());
    if (next !== was) save(batteryLog, 0, next);
  }, [health, day, id, fixed]);
  return read;
}

/** A laptop maker calls a battery worn below 80 %. */
export function wearOf(health: number): { word: string; state: "ok" | "warn" | "low" } {
  if (health >= 80) return { word: "Good", state: "ok" };
  return health >= 60 ? { word: "Worn", state: "warn" } : { word: "Very worn", state: "low" };
}

/** Thousandths of a watt-hour as "52.6 Wh". */
export function wattText(locale: string, milli: number | undefined): string {
  if (milli === undefined) return "–";
  return `${new Intl.NumberFormat(localesOf(locale), { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(milli / 1000)} Wh`;
}
