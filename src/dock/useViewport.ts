import { useEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { overreach } from "./glassLayout";
import type { Viewport } from "./glassLayout";
import type { DockCore, DockPlacement, PageFit } from "../ipc/core";

/** What the browser says of the page's size, each in its own way. */
export interface PageSizes {
  /** The box the glass is placed in, as laid out: with its fraction. 0 by 0 before it is. */
  box: Viewport;
  /** `visualViewport`, which keeps the fraction; `inner` where there is none. */
  visual: Viewport;
  /** `innerWidth` and `innerHeight`: whole numbers. */
  inner: Viewport;
}

/**
 * The size an element is laid out at, with its fraction and before any
 * transform: what `right` and `bottom` inside it are measured from. The
 * dock's band pulses (it scales to 0.985 and back), and the box as drawn,
 * `getBoundingClientRect`, shrinks with it; read then, the glass would
 * be placed for a page 1.5% smaller than it is (KD-316). The computed
 * width and height are the layout's own. 0 by 0 where there is none (not
 * laid out, or a page that computes no style).
 */
export function layoutSize(box: Element | null): Viewport {
  if (!box) return { width: 0, height: 0 };
  const style = getComputedStyle(box);
  const width = Number.parseFloat(style.width);
  const height = Number.parseFloat(style.height);
  return Number.isFinite(width) && Number.isFinite(height) ? { width, height } : { width: 0, height: 0 };
}

/** Every reading of the page's size, for the log line that says which was used. */
export function pageSizes(box: Element | null): PageSizes {
  const inner = { width: window.innerWidth, height: window.innerHeight };
  const seen = window.visualViewport;
  const visual = seen ? { width: seen.width, height: seen.height } : inner;
  return { box: layoutSize(box), visual, inner };
}

/**
 * The page's size as the glass is placed in it: the box's own, since that
 * is what `right` and `bottom` are measured from; before it is laid out,
 * the visual viewport's.
 */
export function pageSize(sizes: PageSizes): Viewport {
  return sizes.box.width > 0 && sizes.box.height > 0 ? sizes.box : sizes.visual;
}

/**
 * The page's size in CSS pixels with its fraction, kept current as the
 * window is resized and each time `when` changes (the dock's placement:
 * a change of scale can move the fraction and leave the whole number as
 * it was, and then no resize is told). `box` is the element the glass is
 * placed in.
 */
export function useViewport(box?: RefObject<Element | null>, when?: unknown): Viewport {
  const read = () => pageSize(pageSizes(box?.current ?? null));
  const [size, setSize] = useState(read);
  useEffect(() => {
    const update = () => {
      const next = pageSize(pageSizes(box?.current ?? null));
      setSize((was) => (was.width === next.width && was.height === next.height ? was : next));
    };
    window.addEventListener("resize", update);
    window.visualViewport?.addEventListener("resize", update);
    update();
    return () => {
      window.removeEventListener("resize", update);
      window.visualViewport?.removeEventListener("resize", update);
    };
  }, [box, when]);
  return size;
}

/** The page in its window, as the log gets it: three decimals are more than a layout keeps. */
export function pageFit(sizes: PageSizes, placement: Pick<DockPlacement, "windowWidthPx" | "windowHeightPx">, ratio: number): PageFit {
  const page = pageSize(sizes);
  const round = (value: number) => Math.round(value * 1000) / 1000;
  return {
    boxWidth: round(sizes.box.width),
    boxHeight: round(sizes.box.height),
    visualWidth: round(sizes.visual.width),
    visualHeight: round(sizes.visual.height),
    innerWidth: sizes.inner.width,
    innerHeight: sizes.inner.height,
    ratio,
    windowWidthPx: placement.windowWidthPx,
    windowHeightPx: placement.windowHeightPx,
    beyondRight: round(overreach(page.width, placement.windowWidthPx, ratio)),
    beyondBottom: round(overreach(page.height, placement.windowHeightPx, ratio)),
  };
}

/**
 * Tells the core how the page stands in its window, for the log: once for
 * each placement and each size, never the same twice. A glass a pixel off
 * its place at a scale like 125% can then be read from the log (KD-265).
 */
export function useFitReport(
  report: DockCore["reportPageFit"],
  box: RefObject<Element | null>,
  placement: DockPlacement,
  page: Viewport,
): void {
  const said = useRef("");
  useEffect(() => {
    if (!report || placement.windowWidthPx <= 0 || placement.windowHeightPx <= 0) return;
    const fit = pageFit(pageSizes(box.current), placement, window.devicePixelRatio || 1);
    const now = JSON.stringify(fit);
    if (now === said.current) return;
    said.current = now;
    void report(fit).catch(() => undefined);
  }, [report, box, placement, page]);
}
