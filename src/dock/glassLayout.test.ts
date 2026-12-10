import { describe, expect, it } from "vitest";
import type { DockPlacement } from "../ipc/core";
import { glassStyle, moveFrom } from "./glassLayout";

const base: DockPlacement = {
  edge: "bottom",
  size: "m",
  reserve: true,
  glassPx: 62,
  gapPx: 8,
  grownPx: 0,
  movePx: 0,
};

describe("glassStyle", () => {
  it("sits on the reserved gap, from the screen-edge side, while keeping windows clear", () => {
    expect(glassStyle(base, 1, false)).toEqual({
      left: 0,
      right: 0,
      height: "62px",
      bottom: "8px",
    });
  });

  it("uses physical pixels, so the glass top meets the band at any scale", () => {
    // 125%: 78 px of glass is 62.4 CSS px; 10 px of gap is 8.
    expect(
      glassStyle({ ...base, glassPx: 78, gapPx: 10 }, 1.25, false),
    ).toMatchObject({
      height: "62.4px",
      bottom: "8px",
    });
  });

  it("anchors to the inner side when floating, and to the edge side while moving", () => {
    const floating = { ...base, reserve: false, gapPx: 0 };
    expect(glassStyle(floating, 1, false)).toMatchObject({ top: 0 });
    expect(glassStyle({ ...floating, gapPx: 20 }, 1, true)).toMatchObject({
      bottom: "20px",
    });
  });

  it("stays on the edge side while the window has room for magnified icons", () => {
    const floating = { ...base, reserve: false, gapPx: 0 };
    expect(glassStyle({ ...floating, grownPx: 16 }, 1, false)).toMatchObject({
      bottom: "0px",
    });
    expect(glassStyle(floating, 1, true)).toMatchObject({ bottom: "0px" });
  });

  it("works on every edge", () => {
    expect(glassStyle({ ...base, edge: "top" }, 1, false)).toMatchObject({
      top: "8px",
      height: "62px",
    });
    expect(glassStyle({ ...base, edge: "left" }, 1, false)).toMatchObject({
      left: "8px",
      width: "62px",
    });
    expect(
      glassStyle({ ...base, edge: "right", reserve: false }, 1, false),
    ).toMatchObject({ left: 0 });
  });
});

describe("moveFrom", () => {
  it("starts the glass where it was, on the axis of its edge", () => {
    // Turning reserve on moves the glass 12 px toward the edge (down).
    expect(moveFrom({ ...base, movePx: 12 }, 1)).toBe("translateY(-12px)");
    expect(moveFrom({ ...base, movePx: -12 }, 1)).toBe("translateY(12px)");
    expect(moveFrom({ ...base, edge: "top", movePx: 15 }, 1.25)).toBe(
      "translateY(12px)",
    );
    expect(moveFrom({ ...base, edge: "left", movePx: 12 }, 1)).toBe(
      "translateX(12px)",
    );
    expect(moveFrom({ ...base, edge: "right", movePx: 12 }, 1)).toBe(
      "translateX(-12px)",
    );
  });
});
