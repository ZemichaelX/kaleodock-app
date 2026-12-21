import { useEffect } from "react";

/**
 * Tells the core each time a frame has been drawn (two animation frames
 * after it began), until the core says the dock counts as on screen
 * (`report` resolves `true`). The core hides the Windows taskbar only then:
 * the page can't tell whether its window is shown, so the core decides.
 */
export function useDrawnOnScreen(report: () => Promise<boolean>): void {
  useEffect(() => {
    let frame = 0;
    let stopped = false;
    const draw = () => {
      // The first callback runs before the frame is drawn, the second after it.
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => {
          void report().then((counted) => {
            if (!counted && !stopped) draw();
          });
        });
      });
    };
    draw();
    return () => {
      stopped = true;
      cancelAnimationFrame(frame);
    };
  }, [report]);
}
