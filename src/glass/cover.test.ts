import { describe, expect, it } from "vitest";
import { covers } from "./cover";
import type { Thing } from "./cover";

const thing = (left: number, top: number, right: number, bottom: number, rest: Partial<Thing> = {}): Thing => ({ left, top, right, bottom, part: null, round: false, ...rest });
const at = (things: readonly Thing[], width = 344, height = 164) => covers(things, width, height).map(({ left, top, right, bottom, radius }) => [left, top, right, bottom, radius]);

describe("the boxes behind a widget's texts", () => {
  it("reach 9 px past a line beside it and 6 px above and below, with its corners half its height", () => {
    expect(at([thing(40, 60, 100, 76)])).toEqual([[31, 54, 109, 82, 14]]);
    expect(at([thing(40, 60, 100, 70)])).toEqual([[31, 54, 109, 76, 11]]);
  });

  it("keep 6 px clear of the widget's edge", () => {
    expect(at([thing(8, 8, 340, 160)])).toEqual([[6, 6, 338, 158, 14]]);
  });

  it("are one where they touch, and where that one touches another", () => {
    // The first and the last meet through the one between them.
    expect(at([thing(20, 20, 60, 30), thing(20, 80, 60, 90), thing(20, 40, 120, 70)])).toEqual([[11, 14, 129, 96, 14]]);
    expect(at([thing(20, 20, 60, 30), thing(20, 80, 60, 90)])).toHaveLength(2);
  });

  it("take what shares a line across, its value at the right end too", () => {
    const head = {};
    expect(at([thing(16, 16, 80, 30, { part: head }), thing(280, 16, 328, 30, { part: head })])).toEqual([[7, 10, 337, 36, 13]]);
  });

  it("stay round behind a clock's face, with what is in it, and join no other", () => {
    expect(at([thing(20, 20, 120, 120, { round: true }), thing(50, 60, 90, 76), thing(124, 60, 200, 76)])).toEqual([
      [14, 14, 126, 126, 56],
      [115, 54, 209, 82, 14],
    ]);
  });

  it("are there only where a desktop icon's name lies behind a line of theirs (KD-576)", () => {
    const things = [thing(20, 20, 120, 40), thing(20, 100, 120, 116), thing(20, 118, 200, 134)];
    const over = (...places: [number, number, number, number][]) => covers(things, 344, 164, places).map(({ top }) => top);
    // A folder beside it, and one in the clear glass between two blocks.
    expect(over([-110, 0, -10, 130], [150, 45, 250, 95])).toEqual([]);
    // One block's own box, and the whole of it where one of its lines is on the name.
    expect(over([90, 30, 190, 50])).toEqual([14]);
    expect(over([190, 120, 290, 150])).toEqual([94]);
    expect(over([100, 0, 130, 164])).toEqual([14, 94]);
  });

  it("are none where nothing is drawn", () => {
    expect(at([])).toEqual([]);
  });
});
