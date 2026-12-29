// On this day: how the widget reaches Wikipedia's list, and writes a year.
import { useMemo } from "react";
import type { HistoryDay } from "../../ipc/bindings";
import { useOnline } from "./core";
import type { Reading } from "./core";

export type { HistoryDay };

/** The way to the day's events (src-tauri/src/online/history.rs). */
export interface HistoryCore {
  /** `midnight` is when the day began here; until this PC's turn to ask, the answer is the list before it. */
  day: (month: number, day: number, midnight: number) => Promise<Reading<HistoryDay>>;
  /** Opens an article in the browser. */
  open: (url: string) => void;
  backOnline: () => Promise<unknown>;
}

/** Today's events; tomorrow's come some time in the night, each PC's at its own (kaleo_core::online::history). */
export function useHistory(core: HistoryCore, now: number): Reading<HistoryDay> | null {
  const date = new Date(now);
  const month = date.getMonth() + 1;
  const day = date.getDate();
  const midnight = new Date(date.getFullYear(), month - 1, day).getTime();
  const read = useMemo(() => () => core.day(month, day, midnight), [core, month, day, midnight]);
  return useOnline(read, core.backOnline);
}

/** When the list's day last began, and whether that is today: another day's never goes without its date. */
export function dayOf(list: Pick<HistoryDay, "month" | "day"> | null, now: number): { at: number; today: boolean } {
  const today = new Date(now);
  if (!list || (list.month === today.getMonth() + 1 && list.day === today.getDate())) return { at: now, today: true };
  const at = new Date(today.getFullYear(), list.month - 1, list.day).getTime();
  // On 1 January, the 31st is last year's.
  return { at: at > now ? new Date(today.getFullYear() - 1, list.month - 1, list.day).getTime() : at, today: false };
}

/** "1933", "63 BC". */
export const yearWord = (year: number): string => (year < 0 ? `${String(-year)}\u00a0BC` : String(year));

/** Whose words these are: it goes with every one of them. */
export const CREDIT = "From Wikipedia, CC BY-SA 4.0";
