import { describe, expect, it } from "vitest";
import { caught, dipOf, keyed } from "./Corners";

const SIZES = [
  { depth: 48, least: 64, slight: 208, rounded: 375, pill: 500, now: 375 },
  { depth: 62, least: 64, slight: 193, rounded: 387, pill: 500, now: 387 },
  { depth: 76, least: 64, slight: 184, rounded: 394, pill: 500, now: 394 },
];

describe("the slider of the bar's corners", () => {
  it("catches at the named choices and nowhere else", () => {
    for (const slider of SIZES) {
      const at = (dip: number) => (dip * 1000) / slider.depth;
      for (const named of [slider.slight, slider.rounded, slider.pill]) {
        expect(caught(named - at(0.7), slider)).toBe(named);
        expect(caught(named, slider)).toBe(named);
        expect(caught(named - at(1.5), slider)).toBe(named - at(1.5));
      }
      expect(caught(slider.least, slider)).toBe(slider.least);
    }
  });

  it("goes a pixel with each arrow key, over the named choices too, from end to end", () => {
    for (const slider of SIZES) {
      const seen = [slider.least];
      for (;;) {
        const next = keyed("ArrowRight", seen[seen.length - 1] ?? 0, slider);
        if (next === null || next === seen[seen.length - 1]) break;
        seen.push(next);
      }
      expect(seen[seen.length - 1]).toBe(slider.pill);
      expect(seen).toContain(slider.slight);
      expect(seen).toContain(slider.rounded);
      const radii = seen.map((share) => dipOf(share, slider));
      expect(radii).toEqual(radii.map((_, index) => (radii[0] ?? 0) + index));
      const back = [...seen].reverse().slice(1);
      let share = slider.pill;
      for (const before of back) {
        share = keyed("ArrowLeft", share, slider) ?? -1;
        expect(share).toBe(before);
      }
      expect(keyed("Home", share, slider)).toBe(slider.least);
      expect(keyed("End", share, slider)).toBe(slider.pill);
      expect(keyed("Enter", share, slider)).toBeNull();
    }
  });
});
