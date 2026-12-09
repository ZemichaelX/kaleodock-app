import { useEffect } from "react";

/** Calls `onPainted` once, after the browser has put the first frame on screen. */
export function useFirstPaint(onPainted: () => unknown): void {
  useEffect(() => {
    // The first rAF runs before the frame is painted, the second after it.
    let second = 0;
    const first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        void onPainted();
      });
    });
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [onPainted]);
}
