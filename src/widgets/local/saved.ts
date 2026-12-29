import { createContext, useContext, useEffect } from "react";

// Everything a widget keeps goes through here: into the page's storage,
// which every page reads, and as a copy to the core, which can say whether
// it is on the disk (src-tauri/src/local/saved.rs). WebView2 writes the
// storage later and tells nobody when the disk is full.

export interface SavedEntry {
  key: string;
  /** null for one that was taken away. */
  value: string | null;
  /** When, in milliseconds since 1970. */
  at: number;
}

/** What isn't on the disk yet. */
export interface Unsaved {
  keys: readonly string[];
  /** The disk is full, not something else. */
  full: boolean;
}

export interface SavedCore {
  saveWidget: (key: string, value: string | null, at: number) => Promise<unknown>;
  savedWidgets: () => Promise<readonly SavedEntry[]>;
}

/** Where a key's time is. The newer of the page's entry and the core's copy counts. */
const TIME = "kaleo.at.";

/** What Kaleo writes down itself every few minutes, not the user: the day's use of the PC and the battery's health. No copy. */
const OWN = ["kd.use.", "kd.battery."];

const COPIED = ["kd.", "kaleo.focus.", "kaleo.online.", "kaleo.weather."];

const copied = (key: string) => COPIED.some((start) => key.startsWith(start)) && !OWN.some((start) => key.startsWith(start));

let core: SavedCore | null = null;

/** Where the copies go, from src/main.tsx on. Without it (the library's previews) there are none. */
export function sendSaved(to: SavedCore | null): void {
  core = to;
}

const timeOf = (key: string) => Number(window.localStorage.getItem(TIME + key) ?? 0) || 0;

function write(key: string, text: string | null, at: number): void {
  if (text === null) {
    window.localStorage.removeItem(key);
    window.localStorage.removeItem(TIME + key);
  } else {
    window.localStorage.setItem(key, text);
    if (copied(key)) window.localStorage.setItem(TIME + key, String(at));
  }
}

/** Saves `text` under `key`, or takes it away. Whether the page's storage took it: the core has its copy either way. */
export function put(key: string, text: string | null): boolean {
  let at = Date.now();
  let took = true;
  try {
    // The clock may have been set back since.
    at = Math.max(at, timeOf(key) + 1);
    write(key, text, at);
  } catch {
    // Storage off, or over its own limit.
    took = false;
  }
  if (copied(key)) void core?.saveWidget(key, text, at).catch(() => undefined);
  return took;
}

/**
 * Puts the page's storage and the core's copies together, at the start of
 * the dock's page: what the disk had no room for in one of them comes from
 * the other. Every page hears what changed, as a storage event.
 */
export async function matchSaved(from: SavedCore): Promise<void> {
  const kept = new Map((await from.savedWidgets()).map((entry) => [entry.key, entry]));
  try {
    for (const { key, value, at } of kept.values()) {
      const was = window.localStorage.getItem(key);
      if (value === null || !copied(key) || (was !== null && timeOf(key) >= at)) continue;
      write(key, value, at);
      window.dispatchEvent(new StorageEvent("storage", { key, oldValue: was, newValue: value }));
    }
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index);
      const text = key === null ? null : window.localStorage.getItem(key);
      if (key === null || text === null || !copied(key)) continue;
      // From a version that made no copies it has no time yet: any is newer than none.
      const at = Math.max(timeOf(key), 1);
      if ((kept.get(key)?.at ?? 0) < at) void from.saveWidget(key, text, at).catch(() => undefined);
    }
  } catch {
    // Storage off: the copies are all there is.
  }
}

/**
 * The numbers of the widgets that were taken out of the dock and are nowhere
 * now. What they keep stays under its keys for the next one of their kind,
 * and who looks through all that is kept passes it over meanwhile: a timer
 * no widget has isn't one the Island shows.
 */
export const TAKEN_OUT = "kaleo.takenOut";

/** Sent in this page when an entry is saved: a storage event only reaches the other pages. */
export const SAVED = "kl-saved";

export function takenOut(): ReadonlySet<number> {
  try {
    const kept: unknown = JSON.parse(window.localStorage.getItem(TAKEN_OUT) ?? "[]");
    return new Set(Array.isArray(kept) ? kept.filter((id): id is number => typeof id === "number") : []);
  } catch {
    return new Set();
  }
}

export function noteTakenOut(ids: readonly number[]): void {
  try {
    const was = window.localStorage.getItem(TAKEN_OUT);
    const now = ids.length === 0 ? null : JSON.stringify([...ids].sort((a, b) => a - b));
    if (now === was) return;
    if (now === null) window.localStorage.removeItem(TAKEN_OUT);
    else window.localStorage.setItem(TAKEN_OUT, now);
    window.dispatchEvent(new CustomEvent(SAVED, { detail: TAKEN_OUT }));
  } catch {
    // Storage off: nothing is kept.
  }
}

/** Forgets what is kept under `prefix` for widgets that are gone, so a new one given an old id starts fresh. */
export function pruneSaved(prefix: string, ids: readonly number[]): void {
  try {
    const keep = new Set(ids.map((id) => prefix + String(id)));
    const gone: string[] = [];
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index);
      if (key?.startsWith(prefix) && !keep.has(key)) gone.push(key);
    }
    for (const key of gone) put(key, null);
  } catch {
    // Storage off: nothing kept to forget.
  }
}

/** Hears which keys a widget keeps, for its card to know whether what isn't saved is its own (Unsaved.tsx). */
export const Keeps = createContext<(key: string) => () => void>(() => () => undefined);

export function useKeeps(key: string): void {
  const tell = useContext(Keeps);
  useEffect(() => tell(key), [tell, key]);
}
