/** Tells the log that `what` couldn't be drawn, and why. */
type Tell = (what: string, why: string) => void;

let tell: Tell | null = null;
const told = new Map<string, number>();
/** One that comes back at every reading fills no log. */
const MOST = 3;

/** Where faults go: the core's log, from src/main.tsx on. */
export function sendFaults(to: Tell | null): void {
  tell = to;
  told.clear();
}

/** The error in its own words, and where in the code it came from. What a person wrote is taken out by the core. */
function wordsOf(error: unknown): string {
  if (!(error instanceof Error)) return "not an error";
  const from = /([\w.-]+\.(?:js|tsx?)[^\s:)]*:\d+:\d+)/.exec(error.stack ?? "")?.[1];
  return `${error.name}: ${error.message}${from ? ` at ${from}` : ""}`;
}

export function tellFault(what: string, error: unknown): void {
  tellWords(what, wordsOf(error));
}

/** The same with a reason that is ours to word. */
export function tellWords(what: string, why: string): void {
  const key = `${what} ${why}`;
  const times = (told.get(key) ?? 0) + 1;
  told.set(key, times);
  if (times <= MOST) tell?.(what, why);
}
