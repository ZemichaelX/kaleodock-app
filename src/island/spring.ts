// A retargetable spring at mass 1 (Figma "Island 2.0 motion" 730:78015):
// a move that is interrupted keeps its velocity and turns from where it
// is. Stepped in fixed 1 ms slices, so a slow frame never blows it up.

export interface SpringSpec {
  stiffness: number;
  damping: number;
}

export interface Spring {
  value: number;
  velocity: number;
  target: number;
}

const SLICE = 1 / 1000;
/**
 * Closer than this, and slower than ten of it a second, counts as settled:
 * half a pixel for a size, one colour step (1/255) for an opacity. That is
 * about the band Figma's settle times use (state change: 283 ms).
 */
export const PX = 0.5;
export const OPACITY = 1 / 255;

/** Moves `spring` on by `seconds` toward its target, settling within `rest`. */
export function advance(
  spring: Spring,
  spec: SpringSpec,
  seconds: number,
  rest = PX,
): Spring {
  let { value, velocity } = spring;
  const steps = Math.min(Math.ceil(Math.max(0, seconds) / SLICE), 1000);
  for (let at = 0; at < steps; at += 1) {
    const force =
      -spec.stiffness * (value - spring.target) - spec.damping * velocity;
    velocity += force * SLICE;
    value += velocity * SLICE;
  }
  if (
    Math.abs(value - spring.target) < rest &&
    Math.abs(velocity) < rest * 10
  ) {
    return { value: spring.target, velocity: 0, target: spring.target };
  }
  return { value, velocity, target: spring.target };
}

export function settled(spring: Spring): boolean {
  return spring.value === spring.target && spring.velocity === 0;
}

/** How long `spec` takes to settle from `from` to `to`, at rest at the start (ms). */
export function settleTime(
  spec: SpringSpec,
  from: number,
  to: number,
  rest = PX,
): number {
  let spring: Spring = { value: from, velocity: 0, target: to };
  let ms = 0;
  while (!settled(spring) && ms < 5000) {
    spring = advance(spring, spec, SLICE, rest);
    ms += 1;
  }
  return ms;
}
