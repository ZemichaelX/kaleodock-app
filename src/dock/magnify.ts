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

/** A slide (drag offsets, in px) close enough to rest to stop animating. */
export function slideAtRest(spring: Spring, target: number): boolean {
  return Math.abs(spring.value - target) < 0.25 && Math.abs(spring.velocity) < 2;
}
