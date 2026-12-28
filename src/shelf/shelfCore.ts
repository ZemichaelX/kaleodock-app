import { useWaits } from "../widgets/FirstWords";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { PxRect } from "../ipc/core";
import { useDropPlace } from "./dropPlaces";
import type { DropPlacesCore } from "./dropPlaces";
import type { ShelfActions, ShelfView } from "./types";

// What the File shelf's widget, its dock tile and its flyout ask of the
// core, and how they keep up with it: the shelf is read when a face is
// made, each time the core says it changed (a file parked, a link taken
// off, Clear all), when its page comes back into sight, when the pointer
// comes onto it, and when the dock tile is pressed. A file can be moved or deleted in Explorer at any time
// and nothing says so: the core asks the disk on each read, so a file
// that is gone reads "Moved or deleted" as soon as the shelf is looked at
// again. The links are Kaleo's own, kept by the core; nothing here reads
// the disk, and nothing reads on a timer.

/** What the shelf asks of the core. */
export interface ShelfCore extends DropPlacesCore {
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
  /**
   * Files were dropped on this window, at this place on its page (CSS
   * px). The core holds them for a moment; the shelf under the drop takes
   * them with `takeDropped`. The paths never pass through the page.
   */
  dropped?: (hear: (x: number, y: number) => void) => Promise<() => void>;
  takeDropped?: () => void;
  /** A press on the dock's tile: its flyout opens above it (`anchor`, physical px), or closes. */
  openFlyout?: (anchor: PxRect, keyboard: boolean) => void;
}

/** A shelf with nothing on it and no core behind it (a page without one): it shows as empty. */
export const NO_SHELF: ShelfCore = {
  read: () => Promise.resolve({ items: [], count: "No files", total: "", summary: "" }),
  listen: () => Promise.resolve(() => undefined),
  remove: () => undefined,
  clearAll: () => undefined,
};

/**
 * Parks files dropped on the shelf: when the core says files were dropped
 * on this window, the shelf takes them if the drop was on its own face
 * (`find` gives that element). A drop anywhere else stays what it was.
 */
export function useShelfDrop(core: ShelfCore, find: () => Element | null): void {
  // The core answers a dragged file "copy" over this face only if it
  // knows where the face is.
  useDropPlace(core, find);
  const where = useRef(find);
  useEffect(() => {
    where.current = find;
  });
  const { dropped, takeDropped } = core;
  useEffect(() => {
    if (!dropped || !takeDropped) return undefined;
    let gone = false;
    let stop: (() => void) | undefined;
    void dropped((x, y) => {
      const box = where.current()?.getBoundingClientRect();
      if (box && x >= box.left && x < box.right && y >= box.top && y < box.bottom) takeDropped();
    }).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [dropped, takeDropped]);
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
  const waits = useWaits();

  // A read is on its way: the pointer coming on again does not ask twice.
  const reading = useRef(0);

  const ask = useCallback(() => {
    const mine = ++asked.current;
    reading.current += 1;
    void waits(core.read())
      .then((next) => {
        // An answer that a later ask overtook is dropped.
        if (next !== null && mine === asked.current) setRead(next);
      })
      .finally(() => {
        reading.current -= 1;
      });
  }, [core, waits]);

  useEffect(() => {
    if (fixed) return undefined;
    ask();
    // In sight again (the desktop was uncovered): what the disk holds
    // may have changed meanwhile.
    const seen = () => {
      if (document.visibilityState === "visible") ask();
    };
    document.addEventListener("visibilitychange", seen);
    let gone = false;
    let stop: (() => void) | undefined;
    void core.listen(ask).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      asked.current += 1;
      document.removeEventListener("visibilitychange", seen);
      stop?.();
    };
  }, [ask, core, fixed]);

  const actions = useMemo<ShelfActions>(
    () => ({
      remove: core.remove,
      clearAll: core.clearAll,
      dragOut: core.dragOut,
      // The pointer came onto the shelf: the user is about to use it, so
      // it asks the disk again (a file may have been moved or deleted in
      // Explorer). Once per coming on, never on a timer.
      look: fixed
        ? undefined
        : () => {
            if (reading.current === 0) ask();
          },
      // The tile is looked at when it is pressed: it reads again, as the
      // flyout it opens does when it is made.
      open: open
        ? () => {
            if (!fixed) ask();
            open();
          }
        : undefined,
    }),
    [ask, core, fixed, open],
  );
  return { view: fixed ?? read, actions };
}
