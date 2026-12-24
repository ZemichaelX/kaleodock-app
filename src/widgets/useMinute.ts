import { useEffect, useState } from "react";

/** Told in this window when the PC's clock jumps: it was put right, or the PC slept. */
export const CLOCK_MOVED = "kaleo-clock";

/** The clock against the page's own steady count, ms. */
const offset = () => Date.now() - performance.now();
let kept = 0;
let watching = 0;
let timer: number | undefined;

function look() {
  window.clearTimeout(timer);
  timer = undefined;
  if (watching === 0 || document.visibilityState !== "visible") return;
  timer = window.setTimeout(look, 60_000 - (Date.now() % 60_000));
  const seen = offset();
  if (Math.abs(seen - kept) < 60_000) return;
  kept = seen;
  window.dispatchEvent(new Event(CLOCK_MOVED));
}

/**
 * Hears within the minute that the clock jumped, or when the page is seen
 * again. One look a minute for all who listen, none while nobody does: a
 * widget needs no `useMinute` of its own for it.
 */
export function onClockMoved(hear: () => void): () => void {
  window.addEventListener(CLOCK_MOVED, hear);
  watching += 1;
  if (watching === 1) {
    kept = offset();
    document.addEventListener("visibilitychange", look);
    look();
  }
  return () => {
    window.removeEventListener(CLOCK_MOVED, hear);
    watching -= 1;
    if (watching > 0) return;
    document.removeEventListener("visibilitychange", look);
    look();
  };
}

/** The time now, again at each minute while the widgets can be seen. */
export function useMinute(fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    let timer: number | undefined;
    const go = () => {
      window.clearTimeout(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      const at = Date.now();
      setNow(at);
      timer = window.setTimeout(go, 60_000 - (at % 60_000));
    };
    go();
    document.addEventListener("visibilitychange", go);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", go);
    };
  }, [fixed]);
  return fixed ?? now;
}
