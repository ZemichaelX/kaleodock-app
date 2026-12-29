import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";

interface Told<T> {
  read: () => Promise<T | null>;
  listen: (listener: (value: T | null) => void) => Promise<() => void>;
}

/**
 * A value read once and then kept up to date by the core's own word, with
 * no timer. As Now playing's `useListened`, in a file the dock's tiles can
 * load too.
 */
export function useHeard<T>(from: Told<T> | undefined, fixed: T | null | undefined): T | null {
  const [value, setValue] = useState<T | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (fixed !== undefined || !from) return undefined;
    let gone = false;
    // Word that came before the first answer is newer than it.
    let heard = false;
    let stop: (() => void) | undefined;
    void from
      .listen((next) => {
        heard = true;
        if (!gone) setValue(next);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    void waits(from.read()).then((next) => {
      if (!gone && !heard) setValue(next);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [from, fixed, waits]);
  return fixed === undefined ? value : fixed;
}
