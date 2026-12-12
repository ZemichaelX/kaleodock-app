import { describe, expect, it } from "vitest";
import { atRest, maxScale, shifts, step, targetScale } from "./magnify";

describe("magnify", () => {
  it("grows the slot under the pointer most and its neighbours less", () => {
    const pitch = 50;
    expect(targetScale(0, pitch)).toBeCloseTo(maxScale);
    const near = targetScale(pitch, pitch);
    const far = targetScale(2 * pitch, pitch);
    expect(near).toBeLessThan(maxScale);
    expect(far).toBeLessThan(near);
    expect(far).toBeGreaterThan(1);
    expect(targetScale(3 * pitch, pitch)).toBe(1);
    expect(targetScale(-pitch, pitch)).toBe(near);
  });

  it("moves slots so grown ones sit side by side, the first one's start fixed", () => {
    const size = 44;
    expect(shifts([1, 1, 1], size)).toEqual([0, 0, 0]);
    const moved = shifts([1.2, 1.35, 1], size);
    // The first grows half each way; moving it by half keeps its start.
    expect(moved[0]).toBeCloseTo(0.1 * size);
    // The second clears the first's growth, then its own half.
    expect(moved[1]).toBeCloseTo(0.2 * size + 0.175 * size);
    // The third only clears the growth before it.
    expect(moved[2]).toBeCloseTo(0.55 * size);
  });

  it("springs to the target and comes to rest", () => {
    let spring = { value: 1, velocity: 0 };
    let frames = 0;
    while (!atRest(spring, maxScale) && frames < 120) {
      spring = step(spring, maxScale, 1 / 60);
      frames++;
    }
    expect(atRest(spring, maxScale)).toBe(true);
    // About the 180 ms of the design, give or take the settle.
    expect(frames).toBeGreaterThan(8);
    expect(frames).toBeLessThan(60);
  });
});
