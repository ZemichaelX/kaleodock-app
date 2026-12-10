import { useLayoutEffect, useState } from "react";
import type { RefObject } from "react";
import { tokens } from "../design/tokens";
import type { DockPlacement } from "../ipc/core";
import { moveFrom } from "./glassLayout";

/**
 * Animates the glass to a new gap (when "Keep windows clear of the dock" is
 * turned on or off) with a transform only, then tells the core, which
 * shrinks the window to the glass's new place. Returns whether the glass is
 * still moving, which decides how it is anchored (see glassStyle).
 */
export function useGlassMove(
  placement: DockPlacement,
  glass: RefObject<HTMLElement | null>,
  settled: () => Promise<void>,
): boolean {
  const [arrived, setArrived] = useState<DockPlacement | null>(null);

  useLayoutEffect(() => {
    if (placement.movePx === 0) return;
    let done = false;
    let frame = 0;
    const finish = () => {
      if (done) return;
      done = true;
      setArrived(placement);
      // Let the final anchoring reach the screen, then the core may resize.
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => void settled());
      });
    };
    const element = glass.current;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!element || still) {
      frame = requestAnimationFrame(finish);
      return () => {
        done = true;
        cancelAnimationFrame(frame);
      };
    }
    const animation = element.animate(
      [
        { transform: moveFrom(placement, window.devicePixelRatio) },
        { transform: "none" },
      ],
      { duration: tokens.dock.placementMs, easing: tokens.dock.easeStandard },
    );
    animation.onfinish = finish;
    return () => {
      done = true;
      animation.cancel();
      cancelAnimationFrame(frame);
    };
  }, [placement, glass, settled]);

  return placement.movePx !== 0 && arrived !== placement;
}
