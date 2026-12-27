import type { CSSProperties } from "react";
import type { DockPlacement } from "../ipc/core";

type Side = "top" | "bottom" | "left" | "right";

const outerSide: Record<DockPlacement["edge"], Side> = {
  bottom: "bottom",
  top: "top",
  left: "left",
  right: "right",
};
const innerSide: Record<DockPlacement["edge"], Side> = {
  bottom: "top",
  top: "bottom",
  left: "right",
  right: "left",
};

/** The dock stands on the left or right edge: its groups stack down the screen. */
export function onSide(edge: DockPlacement["edge"]): boolean {
  return edge === "left" || edge === "right";
}

/** The page's size in CSS pixels (`innerWidth`, `innerHeight`). */
export interface Viewport {
  width: number;
  height: number;
}

/**
 * How far the page reaches past the window's far side, in CSS px, given
 * the window's physical size. At a scale that is no whole number the two
 * differ: at 125% a window 108 px wide is 86.4 CSS px, and the page
 * WebView2 lays out in it is a little wider or a little narrower, never
 * exactly that. Anything anchored to the page's bottom or right sits that
 * much outside the window (or, negative, inside it).
 *
 * `page` has to be the size of the box the glass is placed in, with its
 * fraction (`useViewport`): `window.innerWidth` is a whole number and
 * loses up to a pixel, which at 125% put the glass 8 px from the right
 * edge in place of 10 (KD-265).
 *
 * Between -1 and 2 px; anything else means the window has just been
 * resized and its new size isn't known yet, and counts as 0 for that
 * frame.
 */
export function overreach(page: number, windowPx: number, ratio: number): number {
  const extra = page - windowPx / ratio;
  return extra > -1 && extra < 2 ? extra : 0;
}

/**
 * Where the glass sits inside the dock window. The core sizes the window in
 * physical pixels; dividing by the device pixel ratio here keeps the glass
 * on exact pixels, so its top meets the reserved band at every scale. The
 * far sides (bottom, right) are measured from the window's, not the
 * page's (see `overreach`).
 *
 * The glass is anchored to the side of the window that stays put when the
 * window next changes size: the screen-edge side while space is reserved,
 * the glass is moving, or the window has room inward for magnified icons
 * (it always does once placed); the inner side otherwise. A resize then
 * never makes the glass jump. `holdEdge` is the UI's part of that: the glass
 * is moving, or the pointer is on the dock.
 */
export function glassStyle(
  placement: DockPlacement,
  ratio: number,
  holdEdge: boolean,
  page: Viewport = { width: 0, height: 0 },
): CSSProperties {
  const css = (value: number) => `${String(value)}px`;
  const px = (physical: number) => css(physical / ratio);
  const beyond: Record<Side, number> = {
    top: 0,
    left: 0,
    right: overreach(page.width, placement.windowWidthPx, ratio),
    bottom: overreach(page.height, placement.windowHeightPx, ratio),
  };
  const style: CSSProperties = onSide(placement.edge)
    ? { top: 0, bottom: css(beyond.bottom), width: px(placement.glassPx) }
    : { left: 0, right: css(beyond.right), height: px(placement.glassPx) };
  if (atScreenEdge(placement, holdEdge)) {
    const side = outerSide[placement.edge];
    style[side] = css(placement.gapPx / ratio + beyond[side]);
  } else {
    const side = innerSide[placement.edge];
    style[side] = css(beyond[side]);
  }
  return style;
}

/**
 * How round the glass is: the core's number, which its shadow and the parts
 * of the window that take the pointer have too ("Corners" in Settings).
 */
export function cornerStyle(placement: DockPlacement, ratio: number): CSSProperties {
  return { borderRadius: `${String(placement.radiusPx / ratio)}px` };
}

/**
 * How round the tiles in the bar are, for the `border-radius` of each
 * (Tray.css, DockWidgets.css): 4 px at the slider's low end, 10 as at Slight,
 * and from there on over to the corner the tile has of its own.
 */
export function tileStyle({ tileRound }: DockPlacement): CSSProperties {
  const corner = 4 + (Math.min(tileRound, 1000) * 6) / 1000;
  const own = Math.max(tileRound - 1000, 0) / 1000;
  return { "--dock-tile-corner": `${String(corner)}px`, "--dock-tile-own": String(own) } as CSSProperties;
}

/** The glass is anchored to the window's screen-edge side (`glassStyle`). */
export function atScreenEdge(placement: DockPlacement, holdEdge: boolean): boolean {
  return placement.reserve || holdEdge || placement.grownPx > 0;
}

/** The transform that puts the glass back where it was before a move. */
export function moveFrom(placement: DockPlacement, ratio: number): string {
  // Positive `movePx` is toward the screen edge, so "where it was" is that
  // far toward the inner side.
  const distance = placement.movePx / ratio;
  switch (placement.edge) {
    case "bottom":
      return `translateY(${String(-distance)}px)`;
    case "top":
      return `translateY(${String(distance)}px)`;
    case "left":
      return `translateX(${String(distance)}px)`;
    case "right":
      return `translateX(${String(-distance)}px)`;
  }
}

/**
 * Where the hidden glass waits: past the screen edge by its depth and its
 * gap, so none of it is in the window (bottom slides down, top up, left
 * left, right right).
 */
export function hiddenTransform(placement: DockPlacement, ratio: number): string {
  const distance = (placement.glassPx + placement.gapPx) / ratio;
  switch (placement.edge) {
    case "bottom":
      return `translateY(${String(distance)}px)`;
    case "top":
      return `translateY(${String(-distance)}px)`;
    case "left":
      return `translateX(${String(-distance)}px)`;
    case "right":
      return `translateX(${String(distance)}px)`;
  }
}

/**
 * The glass while the dock is hidden: past the screen edge, or faded where
 * it is with reduced motion. Either way the pointer goes through it to the
 * band, which hears it arrive at the edge (the core clips the window to a
 * strip there).
 */
export function hiddenStyle(placement: DockPlacement, ratio: number, reduced: boolean): CSSProperties {
  if (!placement.hidden) return {};
  return reduced
    ? { opacity: 0, pointerEvents: "none" }
    : { transform: hiddenTransform(placement, ratio), pointerEvents: "none" };
}
