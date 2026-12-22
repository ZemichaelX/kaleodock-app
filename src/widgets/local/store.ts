import { useEffect, useState } from "react";

/**
 * A widget's own settings and content, kept in the page's storage on this
 * PC, one entry per widget. The desktop page and the dock's tile of the
 * same widget each hear the other's changes (a storage event).
 */
export interface Store<T> {
  prefix: string;
  fresh: () => T;
  /** What was saved, checked; null when it can't be read. */
  read: (value: unknown) => T | null;
}

export function keyOf<T>(store: Store<T>, id: number): string {
  return `${store.prefix}.${String(id)}`;
}

export function load<T>(store: Store<T>, id: number): T {
  try {
    const saved = window.localStorage.getItem(keyOf(store, id));
    if (saved === null) return store.fresh();
    return store.read(JSON.parse(saved)) ?? store.fresh();
  } catch {
    return store.fresh();
  }
}

export function save<T>(store: Store<T>, id: number, value: T): void {
  try {
    window.localStorage.setItem(keyOf(store, id), JSON.stringify(value));
  } catch {
    // Storage full or off: the widget still works, unsaved.
  }
}

/** Forgets what removed widgets kept, so a new widget given an old id starts fresh. */
export function prune(prefix: string, ids: readonly number[]): void {
  try {
    const keep = new Set(ids.map((id) => `${prefix}.${String(id)}`));
    const gone: string[] = [];
    for (let at = 0; at < window.localStorage.length; at += 1) {
      const key = window.localStorage.key(at);
      if (key?.startsWith(`${prefix}.`) && !keep.has(key)) gone.push(key);
    }
    for (const key of gone) window.localStorage.removeItem(key);
  } catch {
    // Nothing saved to forget.
  }
}

/** Widget `id`'s entry and a way to change it, given the time of the change. `store` keeps its identity between renders. */
export function useStore<T>(store: Store<T>, id: number, fixed: T | undefined): [T, (change: (was: T, at: number) => T) => void] {
  const [value, setValue] = useState<T>(() => fixed ?? load(store, id));
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    const key = keyOf(store, id);
    const heard = (event: StorageEvent) => {
      if (event.key === key) setValue(load(store, id));
    };
    window.addEventListener("storage", heard);
    return () => {
      window.removeEventListener("storage", heard);
    };
  }, [store, id, fixed]);
  const change = (next: (was: T, at: number) => T) => {
    const at = Date.now();
    setValue((was) => {
      const now = next(was, at);
      if (now !== was) save(store, id, now);
      return now;
    });
  };
  return [fixed ?? value, change];
}
