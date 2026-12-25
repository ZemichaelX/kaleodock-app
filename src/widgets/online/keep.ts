// What one online widget keeps for itself (a repository, a tab), by widget
// id, on this PC. The dock's tile of the same widget reads it too.

import { createContext, useCallback, useContext, useEffect, useState } from "react";
import { pruneSaved, put } from "../local/saved";

const KEY = "kaleo.online.";
/** The library's previews all have this id (src/library/sample.ts): nothing of theirs is kept. */
export const PREVIEW = 0;

export function load<T>(id: number, valid: (value: unknown) => value is T): T | null {
  try {
    const kept: unknown = JSON.parse(window.localStorage.getItem(KEY + String(id)) ?? "null");
    return valid(kept) ? kept : null;
  } catch {
    return null;
  }
}

export function save(id: number, value: unknown): void {
  if (id !== PREVIEW) put(KEY + String(id), JSON.stringify(value));
}

/** What the widget drawn has picked before the user picks. Only the library's previews have one. */
export const Picked = createContext<unknown>(undefined);

/**
 * What a widget keeps, followed from every window: the desktop's widget and
 * its tile in the dock are two pages. A change is made to what is kept by
 * then. `valid` and `none` must be the same from one render to the next.
 */
export function useKept<T>(
  id: number,
  valid: (value: unknown) => value is T,
  none: T,
): [T, (next: (now: T) => T) => void] {
  const sample = useContext(Picked);
  const first = valid(sample) ? sample : none;
  const [kept, setKept] = useState(() => load(id, valid) ?? first);
  useEffect(() => {
    // `storage` is told to the other windows only.
    const again = (event: StorageEvent) => {
      if (event.key === null || event.key === KEY + String(id)) setKept(load(id, valid) ?? first);
    };
    window.addEventListener("storage", again);
    return () => {
      window.removeEventListener("storage", again);
    };
  }, [id, valid, first]);
  const change = useCallback(
    (next: (now: T) => T) => {
      const value = next(load(id, valid) ?? first);
      save(id, value);
      setKept(value);
    },
    [id, valid, first],
  );
  return [kept, change];
}

/** Forgets what widgets that are gone kept. */
export function prune(ids: readonly number[]): void {
  pruneSaved(KEY, ids);
}
