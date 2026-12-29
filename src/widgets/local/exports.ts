// The files apps are writing in the watched folders, for Export progress
// and its tile. Windows lets nobody read how far another app is: there is
// a size and a speed, never a percentage.
import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";
import type { Export, ExportFolder, LocalCore } from "./core";
import { sizeText } from "./files";
import { useHeard } from "./useHeard";
import { MINUTE, daysBetween } from "./when";

export const useExports = (core: Pick<LocalCore, "exports">, fixed: readonly Export[] | undefined): readonly Export[] | null =>
  useHeard<readonly Export[]>(core.exports, fixed);

/** Read again whenever the core has news: `news` changes then. */
export function useFolders(core: Pick<LocalCore, "exports">, news: unknown, fixed: readonly ExportFolder[] | undefined): readonly ExportFolder[] | null {
  const from = core.exports;
  const [folders, setFolders] = useState<readonly ExportFolder[] | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (fixed !== undefined || !from) return undefined;
    let gone = false;
    void waits(from.folders()).then((next) => {
      if (!gone) setFolders(next);
    });
    return () => {
      gone = true;
    };
  }, [from, news, fixed, waits]);
  return fixed ?? folders;
}

/** How long a done one stands in the small sizes. */
const STANDS = 10 * MINUTE;

export interface Standing {
  /** The newest one being written; else the last one done, until it is dismissed or ten minutes are over. */
  now: Export | undefined;
  /** How many more are being written. */
  more: number;
  /** Those being written and those done today, in that order. */
  today: readonly Export[];
}

export function standing(all: readonly Export[], now: number): Standing {
  const today = all.filter((one) => one.state !== "done" || daysBetween(one.ended, now) <= 0);
  const going = today.filter((one) => one.state !== "done");
  const done = today.find((one) => one.state === "done");
  return {
    now: going[0] ?? (done && !done.dismissed && now - done.ended < STANDS ? done : undefined),
    more: Math.max(0, going.length - 1),
    today,
  };
}

/** "18 MB/s"; null until it can be told. */
export function exportSpeed(locale: string, { speed }: Pick<Export, "speed">): string | null {
  if (speed === null) return null;
  return speed === 0 ? "0 MB/s" : `${sizeText(locale, speed)}/s`;
}

export const exportCount = (count: number): string => `${String(count)} ${count === 1 ? "export" : "exports"} today`;
