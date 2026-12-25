import { act, cleanup, render } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { DockPlacement, PageFit } from "../ipc/core";
import { pageFit, pageSize, pageSizes, useFitReport, useViewport } from "./useViewport";
import type { Viewport } from "./glassLayout";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const placement = { edge: "right", windowWidthPx: 108, windowHeightPx: 1000 } as DockPlacement;

/**
 * A page whose box the test sets, with the browser's whole numbers beside
 * it. The box is the layout's own size, as the computed style gives it;
 * `drawn` is the box as drawn, where a transform has made it another.
 */
function page(box: DOMRect, inner = { width: 87, height: 800 }, drawn: DOMRect = box) {
  const computed = {
    width: box.width > 0 ? `${String(box.width)}px` : "auto",
    height: box.height > 0 ? `${String(box.height)}px` : "auto",
  } as CSSStyleDeclaration;
  vi.spyOn(window, "getComputedStyle").mockReturnValue(computed);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(drawn);
  vi.stubGlobal("innerWidth", inner.width);
  vi.stubGlobal("innerHeight", inner.height);
}

describe("the page's size", () => {
  it("is the box the glass is placed in, with its fraction, not the browser's whole number (KD-265)", () => {
    page(new DOMRect(0, 0, 88, 800.8));
    const sizes = pageSizes(document.body);
    expect(sizes.inner).toEqual({ width: 87, height: 800 });
    expect(pageSize(sizes)).toEqual({ width: 88, height: 800.8 });
  });

  it("is the layout's size while the band pulses, not the box as drawn (KD-316)", () => {
    // The pulse scales the band to 0.985: drawn 86.68 wide, laid out 88.
    page(new DOMRect(0, 0, 88, 800.8), undefined, new DOMRect(0.66, 6, 88 * 0.985, 800.8 * 0.985));
    expect(pageSize(pageSizes(document.body))).toEqual({ width: 88, height: 800.8 });
    // And the glass stays where it was: the same correction as at rest.
    expect(pageFit(pageSizes(document.body), placement, 1.25).beyondRight).toBe(1.6);
  });

  it("is the visual viewport's before the box is laid out", () => {
    page(new DOMRect(0, 0, 0, 0));
    vi.stubGlobal("visualViewport", { width: 87.2, height: 800.8, addEventListener: vi.fn(), removeEventListener: vi.fn() });
    expect(pageSize(pageSizes(document.body))).toEqual({ width: 87.2, height: 800.8 });
    expect(pageSize(pageSizes(null))).toEqual({ width: 87.2, height: 800.8 });
  });

  it("is the whole number where there is nothing better", () => {
    page(new DOMRect(0, 0, 0, 0));
    vi.stubGlobal("visualViewport", undefined);
    expect(pageSize(pageSizes(null))).toEqual({ width: 87, height: 800 });
  });
});

describe("the page in its window, for the log", () => {
  it("says every measure, the scale and how far the page reaches past the window", () => {
    page(new DOMRect(0, 0, 88, 800.8));
    vi.stubGlobal("visualViewport", { width: 87.2, height: 800.8, addEventListener: vi.fn(), removeEventListener: vi.fn() });
    expect(pageFit(pageSizes(document.body), placement, 1.25)).toEqual({
      boxWidth: 88,
      boxHeight: 800.8,
      visualWidth: 87.2,
      visualHeight: 800.8,
      innerWidth: 87,
      innerHeight: 800,
      ratio: 1.25,
      windowWidthPx: 108,
      windowHeightPx: 1000,
      beyondRight: 1.6,
      beyondBottom: 0.8,
    });
  });
});

function Band({ at, report, seen }: { at: DockPlacement; report: (fit: PageFit) => Promise<void>; seen: (page: Viewport) => void }) {
  const band = useRef<HTMLDivElement>(null);
  const size = useViewport(band, at);
  useFitReport(report, band, at, size);
  seen(size);
  return <div ref={band} />;
}

describe("the dock's page", () => {
  it("measures its band, tells the core once, and again when the placement brings another size", async () => {
    vi.stubGlobal("devicePixelRatio", 1.25);
    page(new DOMRect(0, 0, 88, 800.8));
    const said: PageFit[] = [];
    const report = (fit: PageFit) => {
      said.push(fit);
      return Promise.resolve();
    };
    let last: Viewport = { width: 0, height: 0 };
    const seen = (size: Viewport) => {
      last = size;
    };
    const view = render(<Band at={placement} report={report} seen={seen} />);
    await act(() => Promise.resolve());
    expect(last).toEqual({ width: 88, height: 800.8 });
    expect(said).toHaveLength(1);
    expect(said[0]?.beyondRight).toBe(1.6);
    // The same placement again: nothing new to say.
    view.rerender(<Band at={{ ...placement }} report={report} seen={seen} />);
    await act(() => Promise.resolve());
    expect(said).toHaveLength(1);
    // The scale changed: the whole number stays and no resize is told,
    // but the placement is new and the band is measured again.
    page(new DOMRect(0, 0, 87, 800));
    vi.stubGlobal("devicePixelRatio", 1);
    view.rerender(<Band at={{ ...placement, windowWidthPx: 87, windowHeightPx: 800 }} report={report} seen={seen} />);
    await act(() => Promise.resolve());
    expect(last).toEqual({ width: 87, height: 800 });
    expect(said).toHaveLength(2);
    expect(said[1]).toMatchObject({ boxWidth: 87, ratio: 1, beyondRight: 0, beyondBottom: 0 });
  });
});
