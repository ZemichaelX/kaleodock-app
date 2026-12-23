import { useEffect, useState } from "react";

/** Told in this window when the PC's clock jumps: it was put right, or the PC slept. */
export const CLOCK_MOVED = "kaleo-clock";

/** The clock against the page's own steady count, ms. */
const offset = () => Date.now() - performance.now();
let kept = offset();

/** One of the widgets looks each minute; the first to see a jump tells the rest. */
function look() {
  const seen = offset();
  if (Math.abs(seen - kept) < 60_000) return;
  kept = seen;
  window.dispatchEvent(new Event(CLOCK_MOVED));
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
      look();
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
