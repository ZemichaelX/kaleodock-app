import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ShelfActions, ShelfView } from "./types";

// What the File shelf's widget, its dock tile and its flyout ask of the
// core, and how they keep up with it: the shelf is read when a face is
// made and again each time the core says it changed (a file parked, a
// link taken off, Clear all). The links are Kaleo's own, kept by the
// core; nothing here reads the disk.

/** What the shelf asks of the core. */
export interface ShelfCore {
  /** The shelf, with what the disk says now. */
  read: () => Promise<ShelfView | null>;
  /** Hears when the shelf changed. Gives back how to stop hearing. */
  listen: (hear: () => void) => Promise<() => void>;
  /** Parks files by their full paths. Only links are kept. */
  add?: (paths: string[]) => Promise<number>;
  /** Takes one link off the shelf. The file itself is never touched. */
  remove: (path: string) => void;
  clearAll: () => void;
  /** Carries the file to whatever app it is dropped on. Missing where the core can't. */
  dragOut?: (path: string) => void;
}

/**
 * The shelf as the core has it, and what its controls do. `open` is the
 * dock tile's press, where there is one.
 */
export function useShelf(
  core: ShelfCore,
  fixed?: ShelfView,
  open?: () => void,
): { view: ShelfView | null; actions: ShelfActions } {
  const [read, setRead] = useState<ShelfView | null>(null);
  const asked = useRef(0);

  const ask = useCallback(() => {
    const mine = ++asked.current;
    void core.read().then((next) => {
      // An answer that a later ask overtook is dropped.
      if (next !== null && mine === asked.current) setRead(next);
    });
  }, [core]);

  useEffect(() => {
    if (fixed) return undefined;
    ask();
    let gone = false;
    let stop: (() => void) | undefined;
    void core.listen(ask).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      asked.current += 1;
      stop?.();
    };
  }, [ask, core, fixed]);

  const actions = useMemo<ShelfActions>(
    () => ({
      remove: core.remove,
      clearAll: core.clearAll,
      dragOut: core.dragOut,
      open,
    }),
    [core, open],
  );
  return { view: fixed ?? read, actions };
}
