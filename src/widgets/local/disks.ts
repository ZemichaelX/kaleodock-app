// The drives and what is on Windows' own, for the Disk space widget and its tile.
import { useEffect, useState } from "react";
import type { Disk, DiskContents, LocalCore } from "./core";
import { useTick } from "./ticker";
import { useRarely } from "./useRarely";
import { MINUTE } from "./when";

/** While the folders are being counted, the widget looks this often. */
const SOON = 5_000;

/** The drives, read again every minute while they can be seen. */
export function useDisks(core: Pick<LocalCore, "readDisks">, fixed: readonly Disk[] | undefined): readonly Disk[] | null {
  const now = useTick("minute", undefined);
  return useRarely(core.readDisks, null, Math.floor(now / MINUTE), fixed);
}

/** What is on Windows' drive. Asking starts a count, so only the size that shows it does. */
export function useContents(read: LocalCore["readContents"], fixed: DiskContents | undefined): DiskContents | null {
  const [contents, setContents] = useState<DiskContents | null>(null);
  const minute = Math.floor(useTick("minute", undefined) / MINUTE);
  useEffect(() => {
    if (fixed !== undefined || !read) return undefined;
    let gone = false;
    let timer: number | undefined;
    const ask = () => {
      read().then(
        (next) => {
          if (gone || !next) return;
          setContents(next);
          if (!next.counted && document.visibilityState === "visible") timer = window.setTimeout(ask, SOON);
        },
        () => undefined,
      );
    };
    ask();
    return () => {
      gone = true;
      window.clearTimeout(timer);
    };
  }, [read, minute, fixed]);
  return fixed ?? contents;
}

/** How full a drive is, 0 to 100. Only a drive without room is 100. */
export function fullOf({ freeMb, sizeMb }: Disk): number {
  if (sizeMb === 0) return 0;
  const full = Math.round((1 - freeMb / sizeMb) * 100);
  return freeMb > 0 ? Math.min(99, full) : full;
}

/** From here on Windows and its updates start to need the room. */
export const stateOf = (full: number): "ok" | "warn" | "low" => (full >= 90 ? "low" : full >= 75 ? "warn" : "ok");

export interface Part {
  key: "apps" | "media" | "rest" | "used" | "free";
  word: string;
  mb: number;
}

/**
 * What fills Windows' drive, in megabytes that add up to its size. Some
 * files count in two folders, so the kinds are held to what is in use.
 */
export function partsOf({ freeMb, sizeMb }: Disk, counted: DiskContents["counted"]): Part[] {
  const used = Math.max(0, sizeMb - freeMb);
  const free: Part = { key: "free", word: "Free", mb: freeMb };
  if (!counted) return [{ key: "used", word: "Used", mb: used }, free];
  const { appsMb, mediaMb } = counted;
  const scale = Math.min(1, used / Math.max(1, appsMb + mediaMb));
  const apps = appsMb * scale;
  const media = mediaMb * scale;
  return [{ key: "apps", word: "Apps and games", mb: apps }, { key: "media", word: "Photos and videos", mb: media }, { key: "rest", word: "Windows and the rest", mb: Math.max(0, used - apps - media) }, free];
}
