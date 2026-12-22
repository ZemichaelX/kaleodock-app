// On this day: how the widget reaches Wikipedia's list, and writes a year.
import { useMemo } from "react";
import type { HistoryDay } from "../../ipc/bindings";
import { useOnline } from "./core";
import type { Reading } from "./core";

export type { HistoryDay };

/** The way to the day's events (src-tauri/src/online/history.rs). */
export interface HistoryCore {
  day: (month: number, day: number) => Promise<Reading<HistoryDay>>;
  /** Opens an article in the browser. */
  open: (url: string) => void;
  backOnline: () => Promise<unknown>;
}

/** Today's events, and tomorrow's from midnight on. */
export function useHistory(core: HistoryCore, now: number): Reading<HistoryDay> | null {
  const date = new Date(now);
  const month = date.getMonth() + 1;
  const day = date.getDate();
  const read = useMemo(() => () => core.day(month, day), [core, month, day]);
  return useOnline(read, core.backOnline);
}

/** "1933", "63 BC". */
export const yearWord = (year: number): string => (year < 0 ? `${String(-year)}\u00a0BC` : String(year));

/** Whose words these are: it goes with every one of them. */
export const CREDIT = "From Wikipedia, CC BY-SA 4.0";
