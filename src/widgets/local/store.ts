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

/** Sent in this page when an entry is saved: a storage event only reaches the other pages. */
const SAVED = "kl-saved";

export function save<T>(store: Store<T>, id: number, value: T): void {
  try {
    const key = keyOf(store, id);
    window.localStorage.setItem(key, JSON.stringify(value));
    queueMicrotask(() => {
      window.dispatchEvent(new CustomEvent(SAVED, { detail: key }));
    });
  } catch {
    // Storage full or off: the widget still works, unsaved.
  }
}

/** Calls `hear` with the key of an entry that changed, here or in another page; null when all of them may have. */
function onChange(hear: (key: string | null) => void): () => void {
  const elsewhere = (event: StorageEvent) => {
    hear(event.key);
  };
  const here = (event: Event) => {
    hear((event as CustomEvent<string>).detail);
  };
  window.addEventListener("storage", elsewhere);
  window.addEventListener(SAVED, here);
  return () => {
    window.removeEventListener("storage", elsewhere);
    window.removeEventListener(SAVED, here);
  };
}

/** Saves a fresh entry if widget `id` has none, for one whose start is by chance: every page then shows the same. */
export function settle<T>(store: Store<T>, id: number): void {
  try {
    if (window.localStorage.getItem(keyOf(store, id)) === null) save(store, id, store.fresh());
  } catch {
    // Storage off: each page has its own.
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
    return onChange((changed) => {
      if (changed === key) setValue(load(store, id));
    });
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

/** Every widget's entry in `store`, as saved. */
function loadAll<T>(store: Store<T>): T[] {
  try {
    const all: T[] = [];
    for (let at = 0; at < window.localStorage.length; at += 1) {
      const key = window.localStorage.key(at);
      if (key?.startsWith(`${store.prefix}.`)) all.push(load(store, Number(key.slice(store.prefix.length + 1))));
    }
    return all;
  } catch {
    return [];
  }
}

/** What every widget with `store` holds, for one that shows another's (Clock names the next alarm). */
export function useAll<T>(store: Store<T>, fixed: readonly T[] | undefined): readonly T[] {
  const [all, setAll] = useState<readonly T[]>(() => fixed ?? loadAll(store));
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    return onChange((changed) => {
      if (changed === null || changed.startsWith(`${store.prefix}.`)) setAll(loadAll(store));
    });
  }, [store, fixed]);
  return fixed ?? all;
}
