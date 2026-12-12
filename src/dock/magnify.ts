// Hover magnification (Figma 392:21311): the slot under the pointer grows
// to 1.35, its neighbours by how close they are, on a spring (stiffness
// 380, damping 30). Transform only: slots move along the dock so grown
// slots never overlap, and grow toward the screen's inside.

export const maxScale = 1.35;
const stiffness = 380;
const damping = 30;
/** Neighbours within this many slot pitches of the pointer grow too. */
const reachInPitches = 2.5;
/** Close enough to rest to stop animating. */
const restScale = 0.0005;
const restSpeed = 0.005;

/** How big a slot wants to be when its centre is `distance` from the pointer. */
export function targetScale(distance: number, pitch: number): number {
  const reach = pitch * reachInPitches;
  const d = Math.abs(distance);
  if (d >= reach) return 1;
  // Cosine falloff: flat at the pointer, smooth at the edge of the reach.
  return 1 + (maxScale - 1) * (0.5 + 0.5 * Math.cos((d / reach) * Math.PI));
}

/**
 * How far each slot moves along the dock so the grown slots sit side by
 * side: the growth of every slot before it, plus half its own (it grows
 * from its centre). The first slot's start stays where it is.
 */
export function shifts(scales: readonly number[], size: number): number[] {
  let before = 0;
  return scales.map((scale) => {
    const own = (scale - 1) * size;
    const shift = before + own / 2;
    before += own;
    return shift;
  });
}

export interface Spring {
  value: number;
  velocity: number;
}

/** Advances a spring toward `target` by `dt` seconds (small fixed steps). */
export function step(spring: Spring, target: number, dt: number): Spring {
  let { value, velocity } = spring;
  const steps = Math.max(1, Math.ceil(dt / (1 / 240)));
  const h = Math.min(dt, 0.1) / steps;
  for (let i = 0; i < steps; i++) {
    const force = stiffness * (target - value) - damping * velocity;
    velocity += force * h;
    value += velocity * h;
  }
  return { value, velocity };
}

export function atRest(spring: Spring, target: number): boolean {
  return Math.abs(spring.value - target) < restScale && Math.abs(spring.velocity) < restSpeed;
}

/** How long a drag slide takes: neighbours opening a gap, an icon settling (Figma 683:69708). */
export const SLIDE_MS = 180;

/** A drag slide (px along the dock): a tween from `from` to `to`, `t` from 0 to 1. */
export interface Slide {
  from: number;
  to: number;
  value: number;
  t: number;
}

/** A slide standing still at `value`. */
export function still(value: number): Slide {
  return { from: value, to: value, value, t: 1 };
}

/** Eases out, close to the dock's standard curve: quick to start, soft to land. */
function easeOut(t: number): number {
  return 1 - (1 - t) ** 3;
}

/**
 * Advances a slide by `dt` seconds toward `target`. A new target starts a
 * fresh tween from where the slide is now, so nothing jumps.
 */
export function slideTo(slide: Slide, target: number, dt: number): Slide {
  const now = slide.to === target ? slide : { from: slide.value, to: target, value: slide.value, t: 0 };
  const t = Math.min(1, now.t + (dt * 1000) / SLIDE_MS);
  return { ...now, t, value: now.from + (now.to - now.from) * easeOut(t) };
}
