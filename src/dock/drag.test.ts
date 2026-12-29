import { describe, expect, it } from "vitest";
import { clampCentre, dropAmong, dropIndex, gaps, landing, movedLabel, onDock, pastThreshold, reorder } from "./drag";
import type { Slot } from "./drag";

// Four apps, 40 px slots every 48 px.
const slots: Slot[] = ["a", "b", "c", "d"].map((key, index) => ({
  key,
  start: index * 48,
  size: 40,
}));

describe("drag geometry", () => {
  it("drops where the icon's centre passes the other apps' centres", () => {
    // b (centre 68) dragged left past a's centre (20).
    expect(dropIndex(slots, "b", 10)).toBe(0);
    expect(dropIndex(slots, "b", 30)).toBe(1);
    // Right past c (116) and d (164).
    expect(dropIndex(slots, "b", 120)).toBe(2);
    expect(dropIndex(slots, "b", 170)).toBe(3);
  });

  it("slides only the apps between the old and new place, one place over", () => {
    expect([...gaps(slots, "b", 3, 48)]).toEqual([
      ["c", -48],
      ["d", -48],
    ]);
    expect([...gaps(slots, "c", 0, 48)]).toEqual([
      ["a", 48],
      ["b", 48],
    ]);
    expect(gaps(slots, "b", 1, 48).size).toBe(0);
    expect(gaps(slots, "gone", 0, 48).size).toBe(0);
  });

  it("keeps the dragged icon between the first and last apps, so Start stays first", () => {
    expect(clampCentre(slots, -100)).toBe(20);
    expect(clampCentre(slots, 500)).toBe(164);
    expect(clampCentre(slots, 90)).toBe(90);
    // Held past the last app, the icon stops at its place but lands last.
    const held = 500;
    expect(clampCentre(slots, held)).toBe(164);
    expect(dropIndex(slots, slots[0]?.key ?? "", held)).toBe(slots.length - 1);
  });

  it("reorders a list", () => {
    const list = slots.map(({ key }) => ({ key }));
    expect(reorder(list, "d", 0).map(({ key }) => key)).toEqual(["d", "a", "b", "c"]);
    expect(reorder(list, "a", 9).map(({ key }) => key)).toEqual(["b", "c", "d", "a"]);
    expect(reorder(list, "x", 0).map(({ key }) => key)).toEqual(["a", "b", "c", "d"]);
  });

  it("treats a wobble within Windows' threshold as a click", () => {
    expect(pastThreshold(3, -4, 4)).toBe(false);
    expect(pastThreshold(5, 0, 4)).toBe(true);
    expect(pastThreshold(0, -5, 4)).toBe(true);
  });

  it("cancels a drop off the dock", () => {
    const glass = { left: 100, top: 20, right: 500, bottom: 82 };
    const view = { width: 1920, height: 90 };
    expect(onDock({ x: 300, y: 50 }, glass, view, false)).toBe(true);
    expect(onDock({ x: 300, y: -40 }, glass, view, false)).toBe(false);
    expect(onDock({ x: 700, y: 50 }, glass, view, false)).toBe(false);
    expect(
      onDock({ x: 50, y: 300 }, { left: 0, top: 100, right: 90, bottom: 500 }, { width: 90, height: 1080 }, true),
    ).toBe(true);
  });

  it("says where a keyboard move put the app", () => {
    expect(movedLabel("Notepad", 2, 7)).toBe("Notepad, moved to position 3 of 7");
  });
});

describe("widgets of different lengths (KD-417)", () => {
  const row = [
    { key: "long", start: 0, size: 200 },
    { key: "short", start: 208, size: 60 },
    { key: "last", start: 276, size: 60 },
  ];

  it("a long one reaches the end of the row, and a short one its beginning", () => {
    expect(dropAmong(row, "long", 0)).toBe(0);
    expect(dropAmong(row, "long", 37)).toBe(0);
    expect(dropAmong(row, "long", 39)).toBe(1);
    expect(dropAmong(row, "long", 136)).toBe(2);
    expect(dropAmong(row, "last", 101)).toBe(1);
    expect(dropAmong(row, "last", 99)).toBe(0);
  });

  it("one from the panel lands behind those it is past the middle of", () => {
    expect([0, 101, 239, 900].map((at) => landing(row, at))).toEqual([0, 1, 2, 3]);
    expect(landing([], 40)).toBe(0);
  });
});
