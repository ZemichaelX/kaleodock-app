import { useEffect, useState } from "react";

/** How often a system widget reads again while it can be seen, ms. */
export const READ_EVERY = 2000;

/**
 * Reads now, then every READ_EVERY while the page can be seen; nothing
 * while it is hidden. `read` should keep its identity between renders
 * (useCallback), or each render starts again. `fixed` is a reading for
 * tests and the design shots, used as is.
 */
export function useReading<T>(read: () => Promise<T | null>, fixed: T | undefined): T | null {
  const [reading, setReading] = useState<T | null>(null);
  useEffect(() => {
    if (fixed !== undefined) return;
    let timer: number | undefined;
    let live = true;
    const next = () => {
      window.clearTimeout(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      void read()
        .then((view) => {
          if (live && view !== null) setReading(view);
        })
        .finally(() => {
          if (live && timer === undefined && document.visibilityState === "visible") {
            timer = window.setTimeout(next, READ_EVERY);
          }
        });
    };
    next();
    document.addEventListener("visibilitychange", next);
    return () => {
      live = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", next);
    };
  }, [read, fixed]);
  return fixed ?? reading;
}
