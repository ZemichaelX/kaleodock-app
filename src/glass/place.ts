import type { CSSProperties } from "react";
import type { WidgetLook } from "../ipc/bindings";
import type { DockPlacement } from "../ipc/core";

/**
 * Where a surface is on its page, in CSS pixels, so that Frost shows the part
 * of the blurred wallpaper that is really behind it (styles/glass.css). A
 * background fixed to the page would do it alone, but it comes loose while
 * the surface is moved by a transform.
 */
export function frostAt(x: number, y: number): CSSProperties {
  return { "--kd-at-x": `${String(x)}px`, "--kd-at-y": `${String(y)}px` } as CSSProperties;
}

/**
 * Where the dock's glass is on its page: against the window's screen-edge
 * side, or its inner side, as `glassStyle` anchors it. `atEdge` is that
 * choice.
 */
export function dockFrostAt(placement: DockPlacement, ratio: number, atEdge: boolean): CSSProperties {
  const { edge, gapPx, glassPx, windowWidthPx, windowHeightPx } = placement;
  const across = edge === "bottom" || edge === "top";
  const room = (across ? windowHeightPx : windowWidthPx) - glassPx;
  // From the window's top or left: the gap if that is the screen edge.
  const first = edge === "top" || edge === "left";
  const px = atEdge ? (first ? gapPx : room - gapPx) : first ? room : 0;
  return across ? frostAt(0, px / ratio) : frostAt(px / ratio, 0);
}

/** How much guard a surface's glass has, for `data-guarded` (styles/glass.css), and how strong the help behind its texts is, for `data-help` (styles/legible.css). */
export function guardOf(look: Pick<WidgetLook, "guard" | "help"> | null | undefined): CSSProperties {
  return {
    ...(look?.guard && { "--kd-guard": `${String(look.guard)}%` }),
    ...(look?.help && { "--kd-help": `${String(look.help)}%` }),
  } as CSSProperties;
}
