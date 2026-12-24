import { useEffect, useLayoutEffect, useRef } from "react";
import type { RefObject } from "react";
import type { DockPlacement } from "../ipc/core";
import motion from "../island/island-motion.json";
import { PX, advance, settleTime } from "../island/spring";
import type { Spring, SpringSpec } from "../island/spring";
import { tokens } from "../design/tokens";
import { hiddenTransform } from "./glassLayout";

/** Points per second in a spring's `linear()` easing. */
const SAMPLES_PER_SECOND = 100;

/**
 * A spring from rest at 0 to 1 as a CSS `linear()` easing, and how long it
 * takes to settle, for a move of `distance` CSS px (it settles within half
 * a pixel, as the Island's do).
 */
export function springEasing(
  spec: SpringSpec,
  distance: number,
): { easing: string; duration: number } {
  const rest = PX / Math.max(distance, 1);
  const duration = settleTime(spec, 0, 1, rest);
  const steps = Math.max(1, Math.ceil((duration / 1000) * SAMPLES_PER_SECOND));
  const points: number[] = [];
  let spring: Spring = { value: 0, velocity: 0, target: 1 };
  for (let step = 0; step < steps; step += 1) {
    points.push(spring.value);
    spring = advance(spring, spec, duration / 1000 / steps, rest);
  }
  points.push(1);
  const easing = `linear(${points.map((point) => String(Math.round(point * 10000) / 10000)).join(", ")})`;
  return { easing, duration };
}

/**
 * Slides the glass out past the screen edge when the core hides the dock,
 * and back in when it returns (Figma "Dock - Auto-hide"): in on the
 * Island's open spring, out on its close spring, with a transform only.
 * When the dock changes place (`changing`) it goes and comes on the dock's
 * own 240 ms curve instead (Figma "Dock - placement" 479:30013), out past
 * the old edge and in from the new one. With reduced motion it fades in
 * place instead. Once the glass has
 * arrived the core is told (`slid`): hidden, it clips the window to a strip
 * at the edge; shown, the shadow comes back. A slide that turns round
 * starts from where the glass is. Nothing runs between slides.
 */
export function useAutoHide(
  placement: DockPlacement,
  glass: RefObject<HTMLElement | null>,
  slid: (hidden: boolean) => Promise<void>,
  reduced: boolean,
): void {
  const ratio = window.devicePixelRatio;
  const away = hiddenTransform(placement, ratio);
  const distance = (placement.glassPx + placement.gapPx) / ratio;
  // The latest shape, read when a slide starts; a change to it alone
  // starts nothing.
  const { changing } = placement;
  const latest = useRef({ away, distance, reduced, changing });
  useLayoutEffect(() => {
    latest.current = { away, distance, reduced, changing };
  }, [away, distance, reduced, changing]);

  const hidden = placement.hidden;
  const shown = useRef(hidden);
  const running = useRef<Animation | null>(null);

  useLayoutEffect(() => {
    if (shown.current === hidden) return;
    shown.current = hidden;
    let done = false;
    let frame = 0;
    const finish = () => {
      if (done) return;
      done = true;
      // Let the last frame reach the screen before the core clips.
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => void slid(hidden));
      });
    };
    const element = glass.current;
    if (!element) {
      finish();
    } else {
      // A slide under way turns round from where the glass is now.
      const now = running.current ? getComputedStyle(element) : null;
      running.current?.cancel();
      const shape = latest.current;
      const animation = shape.reduced
        ? element.animate(
            [
              { opacity: now?.opacity ?? (hidden ? "1" : "0") },
              { opacity: hidden ? "0" : "1" },
            ],
            { duration: motion.reducedMotion.crossFade, easing: "linear" },
          )
        : element.animate(
            [
              { transform: now?.transform ?? (hidden ? "none" : shape.away) },
              { transform: hidden ? shape.away : "none" },
            ],
            shape.changing
              ? { duration: tokens.dock.placementMs, easing: tokens.dock.easeStandard }
              : springEasing(
                  hidden ? motion.springs.close : motion.springs.open,
                  shape.distance,
                ),
          );
      running.current = animation;
      animation.onfinish = () => {
        running.current = null;
        finish();
      };
    }
    return () => {
      done = true;
      cancelAnimationFrame(frame);
    };
  }, [hidden, glass, slid]);

  // Changing place, the core moves the window to the new edge while it
  // shows nothing. Once the glass has been drawn away past that edge, it is
  // told (`slid` again), and only then shows the window and asks for the
  // slide in. Only a new edge counts: the slide off the old one says
  // `slid` itself.
  const { edge } = placement;
  const placedEdge = useRef(edge);
  useLayoutEffect(() => {
    if (placedEdge.current === edge) return;
    placedEdge.current = edge;
    if (!changing || !hidden) return;
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => void slid(true));
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [edge, changing, hidden, slid]);

  useEffect(
    () => () => {
      running.current?.cancel();
    },
    [],
  );
}
