// What a panel's list looked like the last time it was drawn, so that it
// opens at that size while its answer is still on the way and doesn't
// jump when the answer comes (KD-115). Kept for the app's run, and in the
// page's own storage so the first opening after a start has it too. Only
// a height and a count: nothing of what the list held.

/** A list's height in px and how many things it held. */
export interface LastSize {
  height: number;
  count: number;
}

const held = new Map<string, LastSize>();
const keyOf = (name: string) => `kaleo.last-size.${name}`;

function parse(text: string | null): LastSize | null {
  try {
    const value: unknown = JSON.parse(text ?? "null");
    if (typeof value !== "object" || value === null) return null;
    const { height, count } = value as Record<string, unknown>;
    if (typeof height !== "number" || typeof count !== "number") return null;
    if (!Number.isFinite(height) || !Number.isFinite(count) || height <= 0 || height > 4000 || count < 0) return null;
    return { height, count };
  } catch {
    return null;
  }
}

/** The size `name` was last drawn at, or `null` if it never was. */
export function lastSize(name: string): LastSize | null {
  const now = held.get(name);
  if (now) return now;
  try {
    return parse(window.localStorage.getItem(keyOf(name)));
  } catch {
    return null;
  }
}

/** Keeps the size `name` is drawn at now. */
export function keepLastSize(name: string, size: LastSize) {
  const now = held.get(name);
  if (now?.height === size.height && now.count === size.count) return;
  held.set(name, size);
  try {
    window.localStorage.setItem(keyOf(name), JSON.stringify(size));
  } catch {
    // A full or closed storage: the size is still kept for this run.
  }
}

/** For tests: forgets every size. */
export function forgetLastSizes() {
  for (const name of held.keys()) {
    try {
      window.localStorage.removeItem(keyOf(name));
    } catch {
      // Nothing to forget there.
    }
  }
  held.clear();
}
