// How worn the battery is, for the Battery health widget and its tile.
import { localesOf } from "../../tray/clock";
import type { Capacity, LocalCore } from "./core";
import { useTick } from "./ticker";
import { useRarely } from "./useRarely";
import { MINUTE } from "./when";

/** It moves over months; the core keeps its answers longer than this. */
const READ_EVERY = 30 * MINUTE;

/** Null until it is read; `battery` is null in a PC without one. */
export function useCapacity(core: Pick<LocalCore, "readCapacity">, report: boolean, fixed: { battery: Capacity | null } | undefined): { battery: Capacity | null } | null {
  const now = useTick("minute", undefined);
  return useRarely(core.readCapacity, report, Math.floor(now / READ_EVERY), fixed);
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
