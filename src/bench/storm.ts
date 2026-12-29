/**
 * The measurement build's storms (src-tauri/src/bench.rs): the dock page
 * takes a no-op event, or calls a no-op command, 50 times a second, so CI
 * can tell whether either one alone grows WebView2's memory.
 *
 * The page counts what reached it: an event taken, or a command answered.
 * The bench's page-stats writes the count down, and memory-soak.ps1 judges
 * nothing without it. A storm that never blew would read as a flat dock.
 */
declare global {
  interface Window {
    kaleoStorm?: number;
  }
}

/** How often a command is called, in ms. The events come from the core at the same pace. */
export const STORM_EVERY_MS = 20;

export function startStorm(
  kind: string | null,
  listen: (event: string, take: () => void) => Promise<unknown>,
  call: () => Promise<unknown>,
): void {
  if (kind !== "events" && kind !== "invoke") return;
  window.kaleoStorm = 0;
  const count = () => {
    window.kaleoStorm = (window.kaleoStorm ?? 0) + 1;
  };
  if (kind === "events") {
    void listen("kaleo-bench-storm", count);
  } else {
    window.setInterval(() => void call().then(count, () => undefined), STORM_EVERY_MS);
  }
}
