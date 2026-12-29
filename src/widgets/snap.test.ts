import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { GAP, REACH, TILE, snap } from "./snap";

type Tile = Parameters<typeof snap>[2][number];
const ROOM = { x: 1920, y: 1032 };
const M: Tile = { id: 1, size: "M", x: 600, y: 300 };
const L: Tile = { id: 2, size: "L", x: 600, y: 300 };
/** Where an S dropped at (x, y) ends up. */
const s = (x: number, y: number, ...others: Tile[]) => {
  const to = snap({ id: 9, size: "S" }, { x, y }, [{ id: 9, size: "S", x: 1500, y: 700 }, ...others], ROOM);
  return [to.x, to.y];
};

describe("a widget dropped beside another", () => {
  it("over it by 1 px and 7 px out of line goes a gap away and level (KD-338)", () => {
    expect(s(943, 307, M)).toEqual([960, 300]);
    expect(s(437, 293, M)).toEqual([420, 300]);
    expect(s(607, 463, M)).toEqual([600, 480]);
    expect(s(773, 137, M)).toEqual([780, 120]);
  });

  it("goes a gap away from within the reach of the edge or of the gap, and no further", () => {
    for (const x of [936, 944, 952, 960, 968]) expect(s(x, 300, M), String(x)).toEqual([960, 300]);
    expect(s(969, 300, M)).toEqual([969, 300]);
    // Further over it than the reach: the user puts it there.
    expect(s(935, 300, M)).toEqual([935, 300]);
  });

  it("is level with the edge nearest to it, and only within the reach", () => {
    expect(s(960, 487, L)).toEqual([960, 480]);
    expect(s(960, 309, L)).toEqual([960, 309]);
    expect(s(965, 309, L)).toEqual([960, 309]);
  });

  it("keeps clear of every one beside it", () => {
    const below: Tile = { id: 3, size: "M", x: 960, y: 480 };
    expect(s(950, 320, M, below)).toEqual([960, 300]);
    // Into the corner of the two, over both a little.
    expect(s(940, 320, M, below)).toEqual([960, 300]);
  });

  it("stays where it is in a space too narrow for a gap on both sides", () => {
    const right: Tile = { id: 3, size: "S", x: 944 + 180, y: 300 };
    expect(s(950, 303, M, right)).toEqual([950, 303]);
  });

  it("isn't taken off the screen", () => {
    const edge: Tile = { id: 3, size: "S", x: 1750, y: 300 };
    expect(s(1756, 460, edge)).toEqual([1750, 480]);
    const last: Tile = { id: 3, size: "S", x: 1600, y: 300 };
    expect(s(1762, 304, last)[0]).toBe(1762);
  });

  it("stays where it is far from the others, or with none", () => {
    expect(s(100, 107, M)).toEqual([100, 107]);
    expect(s(604, 700, M)).toEqual([604, 700]);
    expect(s(943, 307)).toEqual([943, 307]);
  });

  it("never ends over one it wasn't put well over, wherever it is dropped", () => {
    const others: Tile[] = [M, { id: 3, size: "S", x: 960, y: 300 }, { id: 4, size: "L", x: 780, y: 480 }];
    const over = (x: number, y: number) =>
      others.filter((o) => Math.max(o.x - x - 164, x - o.x - TILE[o.size][0], o.y - y - 164, y - o.y - TILE[o.size][1]) < 0).map((o) => o.id);
    let taken = 0;
    for (let x = 400; x < 1200; x += 3) {
      for (let y = 100; y < 900; y += 3) {
        const [toX = 0, toY = 0] = s(x, y, ...others);
        if (toX === x && toY === y) continue;
        taken++;
        expect(Math.max(Math.abs(toX - x), Math.abs(toY - y))).toBeLessThanOrEqual(GAP + REACH);
        const was = over(x, y);
        expect(over(toX, toY).filter((id) => !was.includes(id)), `${String(x)},${String(y)}`).toEqual([]);
      }
    }
    expect(taken).toBeGreaterThan(1000);
  });

  it("knows the core's sizes and gap", () => {
    const core = readFileSync("crates/core/src/widgets.rs", "utf8");
    expect(core).toContain(`pub const GAP: i32 = ${String(GAP)};`);
    for (const [size, [width, height]] of Object.entries(TILE)) expect(core).toContain(`Self::${size} => (${String(width)}, ${String(height)}),`);
  });
});
