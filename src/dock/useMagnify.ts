import { useCallback, useEffect, useRef } from "react";
import type { PointerEvent, RefObject } from "react";
import { atRest, shifts, step, targetScale } from "./magnify";
import type { Spring } from "./magnify";

interface Magnify {
  onPointerMove: (event: PointerEvent) => void;
  onPointerLeave: () => void;
}

interface Motion {
  /** Pointer position along the list, in CSS px; null when it has left. */
  pointer: number | null;
  springs: Spring[];
  frame: number | null;
  last: number;
}

/**
 * One frame: steps every slot's spring toward its target and writes the
 * transforms. Returns whether anything is still moving.
 */
function advance(
  motion: Motion,
  list: HTMLElement,
  vertical: boolean,
  now: number,
): boolean {
  const slots = [...list.querySelectorAll<HTMLElement>("[data-slot]")];
  const dt = motion.last ? Math.min((now - motion.last) / 1000, 0.05) : 1 / 60;
  motion.last = now;
  const start = (slot: HTMLElement) =>
    vertical ? slot.offsetTop : slot.offsetLeft;
  const length = (slot: HTMLElement) =>
    vertical ? slot.offsetHeight : slot.offsetWidth;
  const first = slots[0];
  const second = slots[1];
  const size = first ? length(first) : 0;
  const pitch = first && second ? start(second) - start(first) : size;
  let moving = false;
  const scales: number[] = [];
  for (const [at, slot] of slots.entries()) {
    // Rest positions (layout, not transforms), so the pointer never chases
    // the slots it moves.
    const centre = start(slot) + length(slot) / 2;
    const target =
      motion.pointer === null ? 1 : targetScale(motion.pointer - centre, pitch);
    const spring = step(
      motion.springs[at] ?? { value: 1, velocity: 0 },
      target,
      dt,
    );
    const settled = atRest(spring, target);
    if (!settled) moving = true;
    const next = settled ? { value: target, velocity: 0 } : spring;
    motion.springs[at] = next;
    scales.push(next.value);
  }
  motion.springs.length = slots.length;
  const moved = shifts(scales, size);
  for (const [at, slot] of slots.entries()) {
    const shift = moved[at] ?? 0;
    const scale = scales[at] ?? 1;
    slot.style.transform =
      shift === 0 ? "" : `translate${vertical ? "Y" : "X"}(${String(shift)}px)`;
    const art = slot.querySelector<HTMLElement>("[data-art]");
    if (art) art.style.transform = scale === 1 ? "" : `scale(${String(scale)})`;
  }
  return moving;
}

/**
 * Magnifies the slots of `list` around the pointer. Runs a frame loop only
 * while something moves, writing transforms straight to the elements (no
 * React render per frame), and stops when every slot is at rest.
 * `vertical`: the dock is on the left or right edge. The list must be the
 * slots' offset parent (positioned).
 */
export function useMagnify(
  list: RefObject<HTMLElement | null>,
  vertical: boolean,
  enabled: boolean,
): Magnify {
  const motion = useRef<Motion>({
    pointer: null,
    springs: [],
    frame: null,
    last: 0,
  });
  const loop = useRef<(now: number) => void>(() => undefined);

  useEffect(() => {
    const state = motion.current;
    loop.current = (now) => {
      state.frame = null;
      const element = list.current;
      if (element && advance(state, element, vertical, now)) {
        state.frame = requestAnimationFrame(loop.current);
      } else {
        state.last = 0;
      }
    };
  }, [list, vertical]);

  useEffect(() => {
    const state = motion.current;
    return () => {
      if (state.frame !== null) cancelAnimationFrame(state.frame);
      state.frame = null;
    };
  }, []);

  const run = useCallback(() => {
    motion.current.frame ??= requestAnimationFrame((now) => {
      loop.current(now);
    });
  }, []);

  const onPointerMove = useCallback(
    (event: PointerEvent) => {
      const element = list.current;
      if (!enabled || !element) return;
      const box = element.getBoundingClientRect();
      motion.current.pointer = vertical
        ? event.clientY - box.top
        : event.clientX - box.left;
      run();
    },
    [enabled, list, run, vertical],
  );

  const onPointerLeave = useCallback(() => {
    motion.current.pointer = null;
    if (enabled) run();
  }, [enabled, run]);

  return { onPointerMove, onPointerLeave };
}
