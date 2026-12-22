import { describe, expect, it } from "vitest";
import motion from "../island/island-motion.json";
import { settleTime } from "../island/spring";
import { springEasing } from "./useAutoHide";

function points(easing: string): number[] {
  const inner = /^linear\((.*)\)$/.exec(easing)?.[1] ?? "";
  return inner.split(", ").map(Number);
}

describe("springEasing", () => {
  it("runs from 0 to 1 over the spring's settle time", () => {
    const { easing, duration } = springEasing(motion.springs.close, 82);
    expect(duration).toBe(settleTime(motion.springs.close, 0, 1, 0.5 / 82));
    const values = points(easing);
    expect(values[0]).toBe(0);
    expect(values.at(-1)).toBe(1);
    // About one point every 10 ms.
    expect(values.length).toBe(Math.ceil(duration / 10) + 1);
  });

  it("moves fast first, then eases in, as a spring does", () => {
    const values = points(springEasing(motion.springs.open, 82).easing);
    const first = (values[1] ?? 0) - (values[0] ?? 0);
    const last = (values.at(-2) ?? 0) - (values.at(-3) ?? 0);
    expect(first).toBeGreaterThan(Math.abs(last));
  });

  it("settles sooner on the stiffer close spring", () => {
    expect(springEasing(motion.springs.close, 82).duration).toBeLessThan(
      springEasing(motion.springs.open, 82).duration,
    );
  });
});
