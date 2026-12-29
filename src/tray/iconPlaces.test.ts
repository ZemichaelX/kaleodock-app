import { describe, expect, it } from "vitest";
import type { MirroredIcon } from "../ipc/core";
import { cells, gridIndex, lineIndex, placedLabel, shortName, step } from "./iconPlaces";

const icon = (id: number, hidden: boolean, name = `App ${String(id)}`): MirroredIcon => ({
  id,
  name,
  picture: null,
  hidden,
  behind: false,
});

describe("Icon places", () => {
  const dock = [icon(1, false), icon(2, false), icon(3, false)];

  it("draw a dragged icon as a place among the rest", () => {
    const drawn = cells(dock, 1, 2).map((cell) => (cell.kind === "icon" ? cell.icon.id : "place"));
    expect(drawn).toEqual([2, 3, "place"]);
    expect(cells(dock, 9, 0).map((cell) => cell.kind)).toEqual(["place", "icon", "icon", "icon"]);
    expect(cells(dock, 2, null).map((cell) => (cell.kind === "icon" ? cell.icon.id : "place"))).toEqual([1, 3]);
    expect(cells(dock, null, 1)).toHaveLength(3);
  });

  it("find the place along the dock by the other icons' centres", () => {
    expect(lineIndex([20, 68, 116], 10)).toBe(0);
    expect(lineIndex([20, 68, 116], 70)).toBe(2);
    expect(lineIndex([20, 68, 116], 500)).toBe(3);
  });

  it("find the place in Hidden icons' grid of three, never past the end", () => {
    expect(gridIndex(5, 5, 8)).toBe(0);
    expect(gridIndex(50, 5, 8)).toBe(1);
    expect(gridIndex(100, 60, 8)).toBe(5);
    expect(gridIndex(300, 5, 8)).toBe(2);
    expect(gridIndex(5, 400, 8)).toBe(8);
    expect(gridIndex(-20, -20, 0)).toBe(0);
  });

  it("move one place from the keyboard, round the ring between the dock and Hidden icons", () => {
    const all = [...dock, icon(7, true), icon(8, true)];
    expect(step(all, 2, true)).toEqual({ hidden: false, index: 2 });
    expect(step(all, 1, false)).toEqual({ hidden: true, index: 2 });
    expect(step(all, 8, true)).toEqual({ hidden: false, index: 0 });
    expect(step(all, 7, false)).toBeNull();
    expect(step(all, 3, true)).toBeNull();
    expect(step(all, 42, true)).toBeNull();
  });

  it("name an icon by its tooltip's first line", () => {
    expect(shortName(icon(1, false, "OneDrive\nUp to date"))).toBe("OneDrive");
    expect(shortName(icon(1, false, ""))).toBe("this icon");
    expect(placedLabel("Steam", { hidden: true, index: 4294967295 }, 3)).toBe("Steam in Hidden icons, 3 of 3");
    expect(placedLabel("Steam", { hidden: false, index: 0 }, 3)).toBe("Steam in the dock, 1 of 3");
  });
});
