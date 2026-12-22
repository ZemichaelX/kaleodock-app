// What one online widget keeps for itself (a repository, a tab), by widget
// id, on this PC. The dock's tile of the same widget reads it too.

const KEY = "kaleo.online.";

export function load<T>(id: number, valid: (value: unknown) => value is T): T | null {
  try {
    const kept: unknown = JSON.parse(window.localStorage.getItem(KEY + String(id)) ?? "null");
    return valid(kept) ? kept : null;
  } catch {
    return null;
  }
}

export function save(id: number, value: unknown): void {
  try {
    window.localStorage.setItem(KEY + String(id), JSON.stringify(value));
  } catch {
    // Storage full or off: the choice holds until the app restarts.
  }
}

/** Forgets what widgets that are gone kept. */
export function prune(ids: readonly number[]): void {
  try {
    const keep = new Set(ids.map((id) => KEY + String(id)));
    for (let at = window.localStorage.length - 1; at >= 0; at -= 1) {
      const key = window.localStorage.key(at);
      if (key?.startsWith(KEY) && !keep.has(key)) window.localStorage.removeItem(key);
    }
  } catch {
    // Storage off: nothing kept to forget.
  }
}
