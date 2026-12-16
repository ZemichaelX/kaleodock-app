import { useEffect, useMemo } from "react";
import type { RefObject } from "react";
import type { DockCore } from "../ipc/core";
import { raisedReporter } from "./raised";
import type { Box } from "./raised";

/** How long a landed drag's lift takes to settle (Apps.css, Tray.css: 180 ms). */
export const LAND_MS = 250;

/**
 * Tells the core what the dock draws beyond its glass, so the window takes
 * the pointer only there and on the glass: a drag's lift (anything under
 * `glass` with `data-dragging`, until LAND_MS after the last lands) and
 * the magnified icons (the returned function, fed by magnify).
 */
export function useRaised(core: DockCore, glass: RefObject<HTMLElement | null>): (boxes: readonly Box[]) => void {
  const reporter = useMemo(
    () =>
      raisedReporter(
        (lifted, icons) => void core.setRaised(lifted, icons),
        () => window.devicePixelRatio,
      ),
    [core],
  );

  useEffect(() => {
    const element = glass.current;
    if (!element) return;
    let landing: number | undefined;
    const check = () => {
      if (element.querySelector("[data-dragging]")) {
        window.clearTimeout(landing);
        landing = undefined;
        reporter.lifted(true);
      } else {
        landing ??= window.setTimeout(() => {
          landing = undefined;
          reporter.lifted(false);
        }, LAND_MS);
      }
    };
    const observer = new MutationObserver(check);
    observer.observe(element, {
      subtree: true,
      attributes: true,
      attributeFilter: ["data-dragging"],
    });
    return () => {
      observer.disconnect();
      window.clearTimeout(landing);
    };
  }, [glass, reporter]);

  return reporter.icons;
}
