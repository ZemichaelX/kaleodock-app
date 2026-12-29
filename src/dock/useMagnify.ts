import { useCallback, useEffect, useLayoutEffect, useRef } from "react";
import type { PointerEvent, RefObject } from "react";
import { atRest, shifts, slideTo, step, still, targetScale } from "./magnify";
import type { Slide, Spring } from "./magnify";
import { follow } from "./patches";
import { grownBox, RAISED_FROM } from "./raised";
import type { Box } from "./raised";
import type { DockPlacement } from "../ipc/core";

/**
 * Where the magnified icons are told: each frame gets the boxes they
 * cover (CSS px, from the window's top left), empty once none is.
 * `edge`: the screen edge the dock is on, which they grow away from.
 */
export interface Raise {
  edge: DockPlacement["edge"];
  report: (boxes: readonly Box[]) => void;
}

/**
 * A drag in progress: the dragged slot sits `offset` px from its rest
 * place, and the others slide by their `gaps` to open the drop slot.
 * `away`: the pointer is off the dock, so the slot is hidden and its old
 * place stays open (the core shows the icon by the pointer).
 */
export interface DragMotion {
  key: string;
  offset: number;
  gaps: ReadonlyMap<string, number>;
  away: boolean;
}

interface Magnify {
  onPointerMove: (event: PointerEvent) => void;
  onPointerLeave: () => void;
  /** The slots changed: place them all again, a new one included. */
  refresh: () => void;
  /** Sets or ends a drag; without one, every slide springs back to 0. */
  setDrag: (drag: DragMotion | null) => void;
  /**
   * The slots were reordered: each starts `from` px off its new rest place
   * (where it was drawn) and springs home, so nothing jumps.
   */
  carry: (from: ReadonlyMap<string, number>) => void;
}

interface Motion {
  /** Pointer position along the list, in CSS px; null when it has left. */
  pointer: number | null;
  /** Each slot's spring, by its `data-slot` key, so a slot added or
   * removed never takes over its neighbour's motion. */
  springs: Map<string, Spring>;
  frame: number | null;
  last: number;
  drag: DragMotion | null;
  /** Each slot's drag slide, by key, in px. */
  slides: Map<string, Slide>;
  /** Where the pointer is, in CSS px in the window, while icons slide under it. */
  at: { x: number; y: number } | null;
}

/**
 * Steps each slot's drag slide toward its gap (0 without a drag), over
 * SLIDE_MS. With `animate` off (reduced motion) slides jump. Returns
 * whether any moves.
 */
function slide(motion: Motion, keys: ReadonlySet<string>, dt: number, animate: boolean): boolean {
  let moving = false;
  for (const key of keys) {
    if (motion.drag?.key === key) {
      motion.slides.set(key, still(motion.drag.offset));
      continue;
    }
    const target = motion.drag?.gaps.get(key) ?? 0;
    const now = motion.slides.get(key) ?? still(0);
    const next = animate ? slideTo(now, target, dt) : still(target);
    if (next.t >= 1) {
      if (target === 0) motion.slides.delete(key);
      else motion.slides.set(key, still(target));
    } else {
      motion.slides.set(key, next);
      moving = true;
    }
  }
  for (const key of motion.slides.keys()) {
    if (!keys.has(key)) motion.slides.delete(key);
  }
  return moving;
}

/**
 * The boxes the magnified slots cover. A slot counts at the bigger of its
 * spring and its target, so a growing icon's box is ahead of it, never
 * behind (the core clips the window to these and the glass).
 */
function raisedBoxes(
  list: HTMLElement,
  slots: readonly HTMLElement[],
  scales: readonly number[],
  targets: readonly number[],
  shiftOf: (at: number) => number,
  dragged: (at: number) => boolean,
  raise: Raise,
): Box[] {
  const boxes: Box[] = [];
  let origin: { x: number; y: number } | null = null;
  const vertical = raise.edge === "left" || raise.edge === "right";
  for (const [at, slot] of slots.entries()) {
    const scale = Math.max(scales[at] ?? 1, targets[at] ?? 1);
    if (scale < RAISED_FROM || dragged(at)) continue;
    if (!origin) {
      const rect = list.getBoundingClientRect();
      origin = { x: rect.left + list.clientLeft, y: rect.top + list.clientTop };
    }
    const shift = shiftOf(at);
    const left = origin.x + slot.offsetLeft + (vertical ? 0 : shift);
    const top = origin.y + slot.offsetTop + (vertical ? shift : 0);
    const rest = { left, top, right: left + slot.offsetWidth, bottom: top + slot.offsetHeight };
    boxes.push(grownBox(rest, scale, raise.edge));
  }
  return boxes;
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
  animate: boolean,
  raise: Raise | null,
): boolean {
  const slots = [...list.querySelectorAll<HTMLElement>("[data-slot]")];
  const dt = motion.last ? Math.min((now - motion.last) / 1000, 0.05) : 1 / 60;
  motion.last = now;
  const start = (slot: HTMLElement) => (vertical ? slot.offsetTop : slot.offsetLeft);
  const length = (slot: HTMLElement) => (vertical ? slot.offsetHeight : slot.offsetWidth);
  const first = slots[0];
  const second = slots[1];
  const size = first ? length(first) : 0;
  const pitch = first && second ? start(second) - start(first) : size;
  let moving = false;
  const scales: number[] = [];
  const targets: number[] = [];
  const keys = new Set<string>();
  // An app dragged off the dock leaves the dock at rest, unmagnified.
  const pointer = motion.drag?.away ? null : motion.pointer;
  for (const slot of slots) {
    // Rest positions (layout, not transforms), so the pointer never chases
    // the slots it moves.
    const centre = start(slot) + length(slot) / 2;
    const target = pointer === null ? 1 : targetScale(pointer - centre, pitch);
    const key = slot.dataset.slot ?? "";
    keys.add(key);
    const spring = step(motion.springs.get(key) ?? { value: 1, velocity: 0 }, target, dt);
    const settled = atRest(spring, target);
    if (!settled) moving = true;
    const next = settled ? { value: target, velocity: 0 } : spring;
    motion.springs.set(key, next);
    scales.push(next.value);
    targets.push(target);
  }
  for (const key of motion.springs.keys()) {
    if (!keys.has(key)) motion.springs.delete(key);
  }
  if (slide(motion, keys, dt, animate)) moving = true;
  const moved = shifts(scales, size);
  const drag = motion.drag;
  const isDragged = (at: number) => drag !== null && drag.key === slots[at]?.dataset.slot;
  // The dragged slot follows the pointer exactly; the others add their
  // slide to magnify's shift.
  const shiftOf = (at: number) =>
    drag !== null && isDragged(at)
      ? drag.offset
      : (moved[at] ?? 0) + (motion.slides.get(slots[at]?.dataset.slot ?? "")?.value ?? 0);
  // Measured before this frame's transforms are written: layout only.
  if (raise) raise.report(raisedBoxes(list, slots, scales, targets, shiftOf, isDragged, raise));
  for (const [at, slot] of slots.entries()) {
    const dragged = isDragged(at);
    const shift = shiftOf(at);
    const scale = scales[at] ?? 1;
    // The dragged icon is lifted in its glass tile (Apps.css), unmagnified;
    // off the dock it hides, and its place stays open.
    if (dragged) slot.dataset.dragging = "";
    else delete slot.dataset.dragging;
    if (dragged && drag?.away) slot.dataset.away = "";
    else delete slot.dataset.away;
    slot.style.transform = shift === 0 ? "" : `translate${vertical ? "Y" : "X"}(${String(shift)}px)`;
    const art = slot.querySelector<HTMLElement>("[data-art]");
    if (art) art.style.transform = scale === 1 || dragged ? "" : `scale(${String(scale)})`;
    follow(slot);
  }
  return moving;
}

/**
 * Magnifies the slots of `list` around the pointer. Runs a frame loop only
 * while something moves, writing transforms straight to the elements (no
 * React render per frame), and stops when every slot is at rest.
 * `vertical`: the dock is on the left or right edge. The list must be the
 * slots' offset parent (positioned). `raise`, when given, is told where
 * the magnified icons are on every frame. `onRest` is told where the
 * pointer is once icons slid under it and rest: the browser says nothing of
 * another one under a pointer that stands still (KD-519).
 */
export function useMagnify(
  list: RefObject<HTMLElement | null>,
  vertical: boolean,
  enabled: boolean,
  raise: Raise | null = null,
  onRest: ((x: number, y: number) => void) | null = null,
): Magnify {
  const motion = useRef<Motion>({
    pointer: null,
    springs: new Map(),
    frame: null,
    last: 0,
    drag: null,
    slides: new Map(),
    at: null,
  });
  const loop = useRef<(now: number) => boolean>(() => false);
  const rests = useRef(onRest);
  useLayoutEffect(() => {
    rests.current = onRest;
  }, [onRest]);

  // A layout effect, so the loop is in place before the slots' own layout
  // effects ask for the first frame.
  useLayoutEffect(() => {
    const state = motion.current;
    loop.current = (now) => {
      const element = list.current;
      return element !== null && advance(state, element, vertical, now, enabled, raise);
    };
  }, [list, vertical, enabled, raise]);

  useEffect(() => {
    const state = motion.current;
    return () => {
      if (state.frame !== null) cancelAnimationFrame(state.frame);
      state.frame = null;
    };
  }, []);

  // Each frame clears its handle before anything else, so a frame that
  // finds nothing to do never leaves the loop looking busy (which would
  // block every later run).
  const run = useCallback(() => {
    const state = motion.current;
    let slid = false;
    const frame = (now: number) => {
      state.frame = null;
      if (loop.current(now)) {
        slid = true;
        state.frame = requestAnimationFrame(frame);
        return;
      }
      state.last = 0;
      if (slid && state.at && !state.drag) rests.current?.(state.at.x, state.at.y);
    };
    state.frame ??= requestAnimationFrame(frame);
  }, []);

  const onPointerMove = useCallback(
    (event: PointerEvent) => {
      const element = list.current;
      if (!enabled || !element) return;
      const box = element.getBoundingClientRect();
      motion.current.pointer = vertical ? event.clientY - box.top : event.clientX - box.left;
      motion.current.at = { x: event.clientX, y: event.clientY };
      run();
    },
    [enabled, list, run, vertical],
  );

  const onPointerLeave = useCallback(() => {
    motion.current.pointer = null;
    motion.current.at = null;
    if (enabled) run();
  }, [enabled, run]);

  // Every slot's transform is written each frame, so a slot that arrives
  // while the others are magnified is placed among them at once rather
  // than at its rest place, under a shifted neighbour.
  const refresh = useCallback(() => {
    if (enabled) run();
  }, [enabled, run]);

  // A drag moves slots with or without magnify (reduced motion only
  // makes the slides jump).
  const setDrag = useCallback(
    (drag: DragMotion | null) => {
      const state = motion.current;
      if (!drag && state.drag) {
        // Released: the dragged slot springs home from where it is.
        state.slides.set(state.drag.key, still(state.drag.offset));
      }
      state.drag = drag;
      run();
    },
    [run],
  );

  const carry = useCallback(
    (from: ReadonlyMap<string, number>) => {
      const state = motion.current;
      state.drag = null;
      for (const [key, value] of from) state.slides.set(key, still(value));
      run();
    },
    [run],
  );

  return { onPointerMove, onPointerLeave, refresh, setDrag, carry };
}
