import { describe, expect, it } from "vitest";
import type { DockPlacement } from "../ipc/core";
import { cornerStyle, glassStyle, hiddenStyle, hiddenTransform, moveFrom, overreach, tileStyle } from "./glassLayout";

const base: DockPlacement = {
  edge: "bottom",
  size: "m",
  reserve: true,
  tileRound: 2000,
  radiusPx: 24,
  glassPx: 62,
  gapPx: 8,
  grownPx: 0,
  movePx: 0,
  windowWidthPx: 1856,
  windowHeightPx: 86,
  hidden: false,
  changing: false,
};

describe("tileStyle", () => {
  it("runs from almost square over Slight's 10 px to each tile's own corners", () => {
    const at = (tileRound: number) => tileStyle({ ...base, tileRound });
    expect(at(0)).toEqual({ "--dock-tile-corner": "4px", "--dock-tile-own": "0" });
    expect(at(500)).toEqual({ "--dock-tile-corner": "7px", "--dock-tile-own": "0" });
    expect(at(1000)).toEqual({ "--dock-tile-corner": "10px", "--dock-tile-own": "0" });
    expect(at(1250)).toEqual({ "--dock-tile-corner": "10px", "--dock-tile-own": "0.25" });
    expect(at(2000)).toEqual({ "--dock-tile-corner": "10px", "--dock-tile-own": "1" });
  });
});

describe("cornerStyle", () => {
  it("is the core's own number at every scale, on each edge", () => {
    expect(cornerStyle(base, 1)).toEqual({ borderRadius: "24px" });
    expect(cornerStyle({ ...base, radiusPx: 30 }, 1.25)).toEqual({ borderRadius: "24px" });
    expect(cornerStyle({ ...base, edge: "left", radiusPx: 57 }, 1.5)).toEqual({ borderRadius: "38px" });
  });
});

describe("glassStyle", () => {
  it("sits on the reserved gap, from the screen-edge side, while keeping windows clear", () => {
    expect(glassStyle(base, 1, false)).toEqual({ left: 0, right: "0px", height: "62px", bottom: "8px" });
  });

  it("uses physical pixels, so the glass top meets the band at any scale", () => {
    // 125%: 78 px of glass is 62.4 CSS px; 10 px of gap is 8.
    expect(glassStyle({ ...base, glassPx: 78, gapPx: 10 }, 1.25, false)).toMatchObject({
      height: "62.4px",
      bottom: "8px",
    });
  });

  it("anchors to the inner side when floating, and to the edge side while moving", () => {
    const floating = { ...base, reserve: false, gapPx: 0 };
    expect(glassStyle(floating, 1, false)).toMatchObject({ top: "0px" });
    expect(glassStyle({ ...floating, gapPx: 20 }, 1, true)).toMatchObject({ bottom: "20px" });
  });

  it("stays on the edge side while the window has room for magnified icons", () => {
    const floating = { ...base, reserve: false, gapPx: 0 };
    expect(glassStyle({ ...floating, grownPx: 16 }, 1, false)).toMatchObject({ bottom: "0px" });
    expect(glassStyle(floating, 1, true)).toMatchObject({ bottom: "0px" });
  });

  it("works on every edge", () => {
    expect(glassStyle({ ...base, edge: "top" }, 1, false)).toMatchObject({ top: "8px", height: "62px" });
    expect(glassStyle({ ...base, edge: "left" }, 1, false)).toMatchObject({ left: "8px", width: "62px" });
    expect(glassStyle({ ...base, edge: "right", reserve: false }, 1, false)).toMatchObject({ left: "0px" });
  });

  it("keeps the glass inside the window where the page is rounded up past it", () => {
    // CI, M at 125%: a 1840 x 108 px window holds a 1472 x 87 CSS px page,
    // which reaches 0.6 px (0.75 px) below the window. Anchored to the
    // page's bottom, the glass sat that much low and the row at the
    // reserved band's top showed the desktop.
    const m125 = { ...base, glassPx: 78, gapPx: 10, windowWidthPx: 1840, windowHeightPx: 108 };
    const style = glassStyle(m125, 1.25, false, { width: 1472, height: 87 });
    expect(style.right).toBe("0px");
    expect(parseFloat(String(style.bottom))).toBeCloseTo(8.6);
    // 175%: Chromium rounds 182 px up to a 105 px page, one past 104.
    const l175 = { ...base, glassPx: 133, gapPx: 14, windowWidthPx: 1808, windowHeightPx: 182 };
    const wide = glassStyle(l175, 1.75, false, { width: 1034, height: 105 });
    expect(parseFloat(String(wide.bottom))).toBeCloseTo(9);
    expect(parseFloat(String(wide.right))).toBeCloseTo(1034 - 1808 / 1.75);
  });

  it("measures the far side of a side dock from the window too", () => {
    const right = { ...base, edge: "right" as const, windowWidthPx: 86, windowHeightPx: 1000 };
    const style = glassStyle(right, 1.25, false, { width: 69, height: 800 });
    expect(parseFloat(String(style.right))).toBeCloseTo(8 / 1.25 + (69 - 86 / 1.25));
    expect(style.bottom).toBe("0px");
  });
});

describe("overreach", () => {
  it("is the page's extra beyond the window, 0 to 2 CSS px", () => {
    expect(overreach(87, 108, 1.25)).toBeCloseTo(0.6);
    expect(overreach(86, 86, 1)).toBe(0);
  });

  it("counts as nothing while the window's new size is not known yet", () => {
    // Just resized: the page already has the new size, the placement not.
    expect(overreach(100, 86, 1)).toBe(0);
    expect(overreach(70, 86, 1)).toBe(0);
  });

  it("is below nothing where the page is narrower than the window, down to a pixel", () => {
    // 108 px at 125% is 86.4 CSS px; a page laid out 86 wide ends 0.4 short.
    expect(overreach(86, 108, 1.25)).toBeCloseTo(-0.4);
    expect(overreach(85.4, 108, 1.25)).toBe(0);
  });

  it("keeps the page's fraction", () => {
    // The same window with a page of 109 and of 110 physical px.
    expect(overreach(87.2, 108, 1.25)).toBeCloseTo(0.8);
    expect(overreach(88, 108, 1.25)).toBeCloseTo(1.6);
  });
});

describe("the glass on the right edge at 125% (KD-265)", () => {
  // The core's numbers: a window 108 px wide, the glass 78 px deep and
  // 10 px from the screen's edge. Right is the glass from window px 20 to
  // 98, whatever the page's own width turns out to be.
  const right: DockPlacement = { ...base, edge: "right", glassPx: 78, gapPx: 10, windowWidthPx: 108, windowHeightPx: 1000 };
  const edges = (page: number) => {
    const style = glassStyle(right, 1.25, false, { width: page, height: 800 });
    const end = (page - Number.parseFloat(String(style.right))) * 1.25;
    return [end - Number.parseFloat(String(style.width)) * 1.25, end];
  };

  it.each([86, 86.4, 87, 87.2, 88])("stands at 20 to 98 px of the window with a page %s CSS px wide", (page) => {
    const [from, to] = edges(page);
    expect(from).toBeCloseTo(20, 6);
    expect(to).toBeCloseTo(98, 6);
  });

  it("stood a pixel and a quarter out when the page was told as a whole number", () => {
    // The fault: the page is 88 wide and `innerWidth` said 87.
    const style = glassStyle(right, 1.25, false, { width: 87, height: 800 });
    const end = (88 - Number.parseFloat(String(style.right))) * 1.25;
    expect(end).toBeCloseTo(99.25);
  });
});

describe("moveFrom", () => {
  it("starts the glass where it was, on the axis of its edge", () => {
    // Turning reserve on moves the glass 12 px toward the edge (down).
    expect(moveFrom({ ...base, movePx: 12 }, 1)).toBe("translateY(-12px)");
    expect(moveFrom({ ...base, movePx: -12 }, 1)).toBe("translateY(12px)");
    expect(moveFrom({ ...base, edge: "top", movePx: 15 }, 1.25)).toBe("translateY(12px)");
    expect(moveFrom({ ...base, edge: "left", movePx: 12 }, 1)).toBe("translateX(12px)");
    expect(moveFrom({ ...base, edge: "right", movePx: 12 }, 1)).toBe("translateX(-12px)");
  });
});

describe("hiddenTransform", () => {
  it("slides the glass past the screen edge by its depth and its gap", () => {
    // A floating M dock at 125%: 78 px of glass, 25 px of gap, 82.4 CSS px.
    const floating = { ...base, reserve: false, glassPx: 78, gapPx: 25 };
    expect(hiddenTransform(floating, 1.25)).toBe("translateY(82.4px)");
    expect(hiddenTransform({ ...floating, edge: "top" }, 1.25)).toBe("translateY(-82.4px)");
    expect(hiddenTransform({ ...floating, edge: "left" }, 1.25)).toBe("translateX(-82.4px)");
    expect(hiddenTransform({ ...floating, edge: "right" }, 1.25)).toBe("translateX(82.4px)");
  });
});

describe("hiddenStyle", () => {
  it("adds nothing while the dock is shown", () => {
    expect(hiddenStyle(base, 1, false)).toEqual({});
    expect(hiddenStyle(base, 1, true)).toEqual({});
  });

  it("keeps the hidden glass past the edge, letting the pointer through to the band", () => {
    const hidden = { ...base, hidden: true, gapPx: 20 };
    expect(hiddenStyle(hidden, 1, false)).toEqual({ transform: "translateY(82px)", pointerEvents: "none" });
  });

  it("fades the hidden glass where it is with reduced motion", () => {
    expect(hiddenStyle({ ...base, hidden: true }, 1, true)).toEqual({ opacity: 0, pointerEvents: "none" });
  });
});
