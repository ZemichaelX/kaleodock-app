import type { PxRect } from "../ipc/bindings";

/**
 * Where a widget's tile stands: one the dock has no room for is not drawn,
 * and what opens from it opens from the "+3" tile it is behind.
 */
export function standIn(tile: Element): Element {
  if (!tile.matches("[data-dropped]")) return tile;
  return tile.parentElement?.querySelector(":scope > .dock-more") ?? tile;
}

/** A tile's rectangle in the dock window, in physical pixels. */
export function anchorOf(element: Element): PxRect {
  const rect = standIn(element).getBoundingClientRect();
  const scale = window.devicePixelRatio;
  return {
    x: Math.round(rect.left * scale),
    y: Math.round(rect.top * scale),
    width: Math.round(rect.width * scale),
    height: Math.round(rect.height * scale),
  };
}
