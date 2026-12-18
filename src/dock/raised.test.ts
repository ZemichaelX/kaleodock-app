import { describe, expect, it, vi } from "vitest";
import { grownBox, raisedReporter, toPxRect } from "./raised";

const slot = { left: 100, top: 20, right: 144, bottom: 64 };

describe("grownBox", () => {
  it("grows away from the screen edge, centred along the dock", () => {
    expect(grownBox(slot, 1.5, "bottom")).toEqual({
      left: 89,
      top: -2,
      right: 155,
      bottom: 64,
    });
    expect(grownBox(slot, 1.5, "top")).toEqual({
      left: 89,
      top: 20,
      right: 155,
      bottom: 86,
    });
    expect(grownBox(slot, 1.5, "left")).toEqual({
      left: 100,
      top: 9,
      right: 166,
      bottom: 75,
    });
    expect(grownBox(slot, 1.5, "right")).toEqual({
      left: 78,
      top: 9,
      right: 144,
      bottom: 75,
    });
  });

  it("is the slot itself at rest", () => {
    expect(grownBox(slot, 1, "bottom")).toEqual(slot);
  });
});

describe("toPxRect", () => {
  it("pads, scales and rounds outward to whole grid steps", () => {
    // 99..145 x 19..65 CSS px at 1.25: 123.75..181.25 x 23.75..81.25 physical.
    expect(toPxRect(slot, 1.25)).toEqual({
      x: 122,
      y: 22,
      width: 60,
      height: 60,
    });
  });

  it("always covers the box", () => {
    for (const ratio of [1, 1.25, 1.5, 1.75, 2]) {
      const rect = toPxRect({ left: 10.3, top: 3.7, right: 57.9, bottom: 61.2 }, ratio);
      expect(rect.x).toBeLessThanOrEqual(10.3 * ratio);
      expect(rect.y).toBeLessThanOrEqual(3.7 * ratio);
      expect(rect.x + rect.width).toBeGreaterThanOrEqual(57.9 * ratio);
      expect(rect.y + rect.height).toBeGreaterThanOrEqual(61.2 * ratio);
    }
  });
});

describe("raisedReporter", () => {
  it("sends only what changed", () => {
    const send = vi.fn<(lifted: boolean, icons: unknown[]) => void>();
    const reporter = raisedReporter(send, () => 1);
    reporter.icons([]);
    reporter.lifted(false);
    expect(send).not.toHaveBeenCalled();

    reporter.icons([slot]);
    reporter.icons([{ ...slot, top: 20.5 }]);
    expect(send).toHaveBeenCalledTimes(1);
    expect(send).toHaveBeenLastCalledWith(false, [{ x: 98, y: 18, width: 48, height: 48 }]);

    reporter.lifted(true);
    expect(send).toHaveBeenLastCalledWith(true, [{ x: 98, y: 18, width: 48, height: 48 }]);
    reporter.icons([]);
    expect(send).toHaveBeenLastCalledWith(true, []);
    expect(send).toHaveBeenCalledTimes(3);
  });

  it("drops empty boxes", () => {
    const send = vi.fn();
    const reporter = raisedReporter(send, () => 1);
    reporter.icons([{ left: 5, top: 5, right: 5, bottom: 9 }]);
    expect(send).not.toHaveBeenCalled();
  });
});
