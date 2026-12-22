// What the game stores are downloading, for Download queue and its tile.
import type { Download, LocalCore } from "./core";
import { usedText } from "./network";
import { HOUR, MINUTE, spanText } from "./when";
import { useReading } from "../useReading";

const nothing = () => Promise.resolve(null);
const both = () => null;

export const useDownloads = (core: Pick<LocalCore, "readDownloads">, fixed: readonly Download[] | undefined): readonly Download[] | null =>
  useReading<null, readonly Download[]>(core.readDownloads ?? nothing, null, both, fixed);

/** Whole percent, never 100 before it is done; null when the store doesn't say. */
export const percentOf = ({ had, wanted }: Download): number | null => (wanted > 0 ? Math.min(99, Math.floor((had / wanted) * 100)) : null);

/** "30s", "4 min", "1h 20m"; null when nobody can say. */
export function leftText({ had, wanted, speed }: Download): string | null {
  if (!speed || wanted <= had) return null;
  const left = ((wanted - had) / speed) * 1000;
  if (left < MINUTE) return `${String(Math.max(5, Math.ceil(left / 5000) * 5))}s`;
  if (left > 99 * HOUR) return null;
  return left < HOUR ? `${String(Math.ceil(left / MINUTE))} min` : spanText(left);
}

/** "2.1 of 3.4 GB", "820 MB of 3.4 GB". */
export function partText(locale: string, { had, wanted }: Download): string {
  const [figure = "", unit = ""] = usedText(locale, had).split(" ");
  const all = usedText(locale, wanted);
  return all.endsWith(` ${unit}`) ? `${figure} of ${all}` : `${figure} ${unit} of ${all}`;
}

/** What stands under its bar. */
export function downloadWords(locale: string, one: Download): string {
  if (one.wanted === 0) return one.paused ? "Paused" : one.store === "epic" ? "In Epic Games" : "Queued";
  if (one.paused) return `Paused, ${partText(locale, one)}`;
  if (!one.runs) return one.had > 0 ? `Queued, ${partText(locale, one)}` : `Queued, ${usedText(locale, one.wanted)}`;
  return partText(locale, one);
}

export function speedOf(locale: string, all: readonly Download[]): string | null {
  const speed = all.reduce((sum, one) => sum + (one.speed ?? 0), 0);
  return speed > 0 ? `${usedText(locale, speed)}/s` : null;
}
