import { useEffect } from "react";
import { dockWaits } from "../glass/follow";

/**
 * Tells the core each time a frame has been drawn (two animation frames
 * after it began), until the core says the dock counts as on screen
 * (`report` resolves `true`). The core hides the Windows taskbar only then:
 * the page can't tell whether its window is shown, so the core decides. A
 * frame in which the dock still waits for its look or its place shows nothing, and isn't
 * told.
 */
export function useDrawnOnScreen(report: () => Promise<boolean>): void {
  useEffect(() => {
    let frame = 0;
    let stopped = false;
    const draw = () => {
      const empty = dockWaits();
      // The first callback runs before the frame is drawn, the second after it.
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => {
          if (empty) {
            draw();
            return;
          }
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
