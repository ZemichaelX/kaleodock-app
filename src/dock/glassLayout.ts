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

/**
 * Where the glass sits inside the dock window. The core sizes the window in
 * physical pixels; dividing by the device pixel ratio here keeps the glass
 * on exact pixels, so its top meets the reserved band at every scale.
 *
 * The glass is anchored to the side of the window that stays put when the
 * window next changes size: the screen-edge side while space is reserved,
 * the glass is moving, or the window has grown (or is about to grow) inward
 * to make room for magnified icons; the inner side otherwise. A resize then
 * never makes the glass jump. `holdEdge` is the UI's part of that: the glass
 * is moving, or the pointer is on the dock and the window grows next.
 */
export function glassStyle(
  placement: DockPlacement,
  ratio: number,
  holdEdge: boolean,
): CSSProperties {
  const px = (physical: number) => `${String(physical / ratio)}px`;
  const horizontal = placement.edge === "bottom" || placement.edge === "top";
  const style: CSSProperties = horizontal
    ? { left: 0, right: 0, height: px(placement.glassPx) }
    : { top: 0, bottom: 0, width: px(placement.glassPx) };
  if (placement.reserve || holdEdge || placement.grownPx > 0) {
    style[outerSide[placement.edge]] = px(placement.gapPx);
  } else {
    style[innerSide[placement.edge]] = 0;
  }
  return style;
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
