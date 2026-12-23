import { describe, expect, it } from "vitest";
import { fitApps, LEAST_SLOT_PX } from "./fit";
import type { Room } from "./fit";

/** What the apps take along the dock once fitted, "More apps" included. */
function taken(room: Room) {
  const { scale, shown } = fitApps(room);
  const slots = 2 + shown + (shown < room.apps ? 1 : 0);
  return scale * (slots * room.slot + (slots - 1) * room.gap);
}

const medium = { slot: 44, gap: 6, opening: 0 };

describe("fitting the apps", () => {
  it("keeps full size while there is room", () => {
    expect(fitApps({ ...medium, free: 1200, apps: 16 })).toEqual({ scale: 1, shown: 16 });
  });

  it("shrinks the slots before it hides any app", () => {
    const { scale, shown } = fitApps({ ...medium, free: 600, apps: 16 });
    expect(shown).toBe(16);
    expect(scale).toBeCloseTo(600 / (18 * 44 + 17 * 6));
  });

  it("never takes more room than there is, at any size, scale and number of apps", () => {
    for (const slot of [34, 44, 54]) {
      for (let free = 110; free <= 2000; free += 7) {
        for (let apps = 0; apps <= 60; apps += 3) {
          const room = { slot, gap: slot / 11, opening: 0, free, apps };
          expect(taken(room), JSON.stringify(room)).toBeLessThanOrEqual(free + 0.001);
          expect(fitApps(room).scale * slot).toBeGreaterThanOrEqual(Math.min(LEAST_SLOT_PX, slot) - 0.001);
        }
      }
    }
  });

  // KD-072: 1920 x 1080 at 150% leaves a side dock 720 px, less the tray.
  it("has room for the tray and the clock with 16 apps on a side dock at 150%", () => {
    const room = { ...medium, free: 720 - 32 - 20 - 236, apps: 16 };
    const { shown } = fitApps(room);
    expect(shown).toBeLessThan(16);
    expect(shown).toBeGreaterThan(8);
    expect(taken(room)).toBeLessThanOrEqual(room.free + 0.001);
    // Half size, the rule before, ran past it.
    expect(0.5 * (18 * 44 + 17 * 6)).toBeGreaterThan(room.free);
  });

  it("hides more than one app or none: the button takes one's place", () => {
    for (let free = 200; free <= 900; free += 1) {
      const { shown } = fitApps({ ...medium, free, apps: 20 });
      expect(shown).not.toBe(19);
    }
  });

  it("doesn't count a slot that is still opening", () => {
    const free = 18 * 44 + 17 * 6;
    expect(fitApps({ ...medium, free, apps: 17, opening: 1 })).toEqual({ scale: 1, shown: 17 });
    expect(fitApps({ ...medium, free, apps: 17 }).scale).toBeLessThan(1);
  });

  it("shows every app where nothing has a size", () => {
    expect(fitApps({ slot: 0, gap: 0, free: 0, apps: 5, opening: 0 })).toEqual({ scale: 1, shown: 5 });
  });
});
