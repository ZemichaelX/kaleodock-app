import { describe, expect, it } from "vitest";
import type { DockPlacement } from "../ipc/core";
import { atScreenEdge, glassStyle } from "../dock/glassLayout";
import { dockFrostAt } from "./place";

const base: DockPlacement = {
  edge: "bottom",
  size: "m",
  gapPx: 10,
  corners: "rounded",
  radiusPx: 24,
  glassPx: 62,
  reserve: true,
  hidden: false,
  changing: false,
  movePx: 0,
  grownPx: 0,
  windowWidthPx: 1904,
  windowHeightPx: 100,
} as unknown as DockPlacement;

const SIDES = { top: ["--kd-at-y", "height"], bottom: ["--kd-at-y", "height"], left: ["--kd-at-x", "width"], right: ["--kd-at-x", "width"] } as const;
const num = (value: unknown) => Number.parseFloat(String(value));

describe("where Frost's picture starts on the dock", () => {
  for (const ratio of [1, 1.25, 1.5]) {
    for (const edge of ["top", "bottom", "left", "right"] as const) {
      for (const reserve of [true, false]) {
        it(`is where the glass is: ${edge}, ${reserve ? "reserved" : "floating"}, ${String(ratio * 100)}%`, () => {
          const upright = edge === "left" || edge === "right";
          const placement = { ...base, edge, reserve, ...(upright && { windowWidthPx: 100, windowHeightPx: 1000 }) };
          const glass = glassStyle(placement, ratio, false);
          const [axis, depth] = SIDES[edge];
          // What CSS makes of the side the glass is anchored to.
          const start = upright ? glass.left : glass.top;
          const end = upright ? glass.right : glass.bottom;
          const expected = start === undefined ? 100 / ratio - num(end) - num(glass[depth]) : num(start);
          const at = dockFrostAt(placement, ratio, atScreenEdge(placement, false)) as Record<string, string>;
          expect(num(at[axis])).toBeCloseTo(expected, 5);
          expect(num(at[axis === "--kd-at-x" ? "--kd-at-y" : "--kd-at-x"])).toBe(0);
        });
      }
    }
  }
});
