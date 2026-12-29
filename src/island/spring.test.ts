import { describe, expect, it } from "vitest";
import motion from "./island-motion.json";
import { advance, settled, settleTime, type Spring } from "./spring";

describe("spring", () => {
  it("settles near Figma's times", () => {
    // Figma: state change 283 ms, close 257 ms, content in 223 ms, out 168 ms
    // (to within its 0.1% band; ours settles a little tighter).
    expect(settleTime(motion.springs.stateChange, 0, 100)).toBeGreaterThan(250);
    expect(settleTime(motion.springs.stateChange, 0, 100)).toBeLessThan(420);
    expect(settleTime(motion.springs.close, 0, 100)).toBeLessThan(380);
    expect(settleTime(motion.springs.contentOut, 0, 1)).toBeLessThan(
      settleTime(motion.springs.contentIn, 0, 1),
    );
  });

  it("barely overshoots, as Figma says", () => {
    let spring: Spring = { value: 0, velocity: 0, target: 100 };
    let most = 0;
    for (let at = 0; at < 600; at += 1) {
      spring = advance(spring, motion.springs.stateChange, 1 / 1000);
      most = Math.max(most, spring.value);
    }
    expect(most).toBeLessThan(100.1);
    expect(settled(spring)).toBe(true);
  });

  it("keeps its velocity when the target moves", () => {
    let spring: Spring = { value: 0, velocity: 0, target: 100 };
    spring = advance(spring, motion.springs.stateChange, 0.05);
    const moving = spring.velocity;
    expect(moving).toBeGreaterThan(0);
    spring = { ...spring, target: 0 };
    expect(spring.velocity).toBe(moving);
    spring = advance(spring, motion.springs.stateChange, 1 / 1000);
    // Still going out for a moment, then turns back: no jump.
    expect(spring.value).toBeGreaterThan(0);
  });

  it("survives a long frame", () => {
    const spring = advance(
      { value: 0, velocity: 0, target: 100 },
      motion.springs.open,
      3,
    );
    expect(spring.value).toBe(100);
  });
});
