import { useEffect } from "react";
import type { RefObject } from "react";
import { tokens } from "../design/tokens";
import type { DockCore } from "../ipc/core";

/** A short dip and glow: transform and opacity only, so it stays on the compositor. */
export const pulseMs = 360;
const pulseDepth = 0.97;
const glowPeak = 0.35;

/**
 * Pulses the dock when it is launched again while running, so a second
 * launch never looks like nothing happened. With reduced motion the dock
 * only glows (opacity), it doesn't move.
 */
export function usePulse(
  core: DockCore,
  band: RefObject<HTMLElement | null>,
  glow: RefObject<HTMLElement | null>,
): void {
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    let running: Animation[] = [];

    const pulse = () => {
      for (const animation of running) animation.cancel();
      running = [];
      const timing = { duration: pulseMs, easing: tokens.dock.easeStandard };
      const still = window.matchMedia(
        "(prefers-reduced-motion: reduce)",
      ).matches;
      if (!still && band.current) {
        running.push(
          band.current.animate(
            [
              { transform: "scale(1)" },
              { transform: `scale(${String(pulseDepth)})`, offset: 0.35 },
              { transform: "scale(1)" },
            ],
            timing,
          ),
        );
      }
      if (glow.current) {
        running.push(
          glow.current.animate(
            [
              { opacity: 0 },
              { opacity: glowPeak, offset: 0.3 },
              { opacity: 0 },
            ],
            timing,
          ),
        );
      }
    };

    void core.onPulse(pulse).then((stop) => {
      if (active) unlisten = stop;
      else stop();
    });
    return () => {
      active = false;
      unlisten?.();
      for (const animation of running) animation.cancel();
    };
  }, [core, band, glow]);
}
