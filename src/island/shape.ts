// The Island's shapes (Figma "Island 2.0" 729:74138): one surface at the
// top centre of its window, whose width, height and corner radius move
// together. Sizes in CSS px.

/** The window (src-tauri/src/island.rs keeps the same numbers). */
export const STAGE = { width: 480, height: 440 } as const;
/**
 * The height of each of the four copies of the glass box the surface is
 * made of (Island.css keeps the same number). A copy shows half the
 * surface and must reach past its middle line by a corner's radius, so
 * the tallest surface is twice this less two radii: 424.
 */
export const BODY = 240;

export interface Shape {
  width: number;
  height: number;
  radius: number;
}

/** Level=Compact: a 44 px pill, as wide as its content. */
export const COMPACT = { height: 44, radius: 22 } as const;
/** Level=Hover, every state but Music: a 64 px pill, as wide as its content. */
export const HOVER = { height: 64, radius: 32 } as const;
/** Level=Hover, State=Music (728:113228): the cover, the controls and the scrubber. */
export const HOVER_MUSIC = { width: 380, height: 108, radius: 28 } as const;
/** Level=Panel (729:74058): 400 wide, as tall as what is live. */
export const PANEL = { width: 400, radius: 28 } as const;
/** The smallest the surface gets: a circle, where it opens from and closes to. */
export const MIN = 44;

/** The heights a surface rests at: each has a shadow of its own, drawn once. */
export const HEIGHTS = [COMPACT.height, HOVER.height, HOVER_MUSIC.height] as const;
export type Height = (typeof HEIGHTS)[number];

/** The radius drawn for a surface in motion: never more than half its width or height. */
export function drawnRadius(shape: Shape): number {
  return Math.max(0, Math.min(shape.radius, shape.width / 2, shape.height / 2));
}

/** A rectangle of the window, in CSS px from its top left. */
export interface Part {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Whether (`x`, `y`) in the window is on `shape`, rounded corners left out. */
export function contains(shape: Shape, x: number, y: number): boolean {
  const left = (STAGE.width - shape.width) / 2;
  const right = left + shape.width;
  if (x < left || x >= right || y < 0 || y >= shape.height) return false;
  const radius = drawnRadius(shape);
  // The centre of the corner circle this point could be outside of.
  const cx = x < left + radius ? left + radius : x > right - radius ? right - radius : x;
  const cy = y < radius ? radius : y > shape.height - radius ? shape.height - radius : y;
  return (x - cx) ** 2 + (y - cy) ** 2 <= radius ** 2;
}

/** The corner bands are cut into rows this tall. */
const ROW = 1;

/**
 * `shape` as rectangles for the core: the part of the window that takes
 * the pointer. The rounded ends are cut into rows one pixel tall, each
 * as wide as the shape is at its narrowest there, so the rectangles are
 * never outside the shape. A press two pixels off the visible edge is
 * never the Island's; the outermost pixel of a curve may pass through
 * to the window behind instead.
 */
export function parts(shape: Shape): Part[] {
  const radius = drawnRadius(shape);
  const left = (STAGE.width - shape.width) / 2;
  const out: Part[] = [];
  const row = (y: number, height: number, inset: number) => {
    const x = Math.ceil(left + inset);
    const width = Math.floor(left + shape.width - inset) - x;
    if (width > 0 && height > 0) out.push({ x, y, width, height });
  };
  // How far the edge is in at `depth` from the top or bottom edge.
  const inset = (depth: number) =>
    depth >= radius ? 0 : radius - Math.sqrt(radius ** 2 - (radius - depth) ** 2);
  const band = Math.ceil(radius / ROW) * ROW;
  const middle = shape.height - 2 * band;
  // Each row by its edge nearer the end of the shape: its narrowest.
  for (let y = 0; y < Math.min(band, shape.height / 2); y += ROW) row(y, ROW, inset(y));
  if (middle > 0) row(band, middle, 0);
  for (let y = Math.max(shape.height - band, shape.height / 2); y < shape.height; y += ROW) {
    const height = Math.min(ROW, shape.height - y);
    row(y, height, inset(shape.height - y - height));
  }
  return out;
}

/**
 * `cut` in the window's physical pixels, as the core takes rectangles.
 * Sideways each shrinks to whole pixels, so none reaches outside the
 * shape. Down the screen each starts and ends on the same whole pixel as
 * its neighbours, so no row is left out between two parts.
 */
export function physical(cut: readonly Part[], ratio: number): Part[] {
  return cut
    .map((part) => {
      const x = Math.ceil(part.x * ratio);
      const y = Math.ceil(part.y * ratio);
      return {
        x,
        y,
        width: Math.floor((part.x + part.width) * ratio) - x,
        height: Math.ceil((part.y + part.height) * ratio) - y,
      };
    })
    .filter((part) => part.width > 0 && part.height > 0);
}

/** What `a` and `b` both cover, as rectangles. */
export function meet(a: readonly Part[], b: readonly Part[]): Part[] {
  const out: Part[] = [];
  for (const one of a) {
    for (const other of b) {
      const x = Math.max(one.x, other.x);
      const y = Math.max(one.y, other.y);
      const width = Math.min(one.x + one.width, other.x + other.width) - x;
      const height = Math.min(one.y + one.height, other.y + other.height) - y;
      if (width > 0 && height > 0) out.push({ x, y, width, height });
    }
  }
  return out;
}

/**
 * Where the pointer may be taken while the surface is on its way from
 * what it draws now (`drawn`) to where it will rest (`target`): what both
 * have. A surface that shrinks is given up at once, one that grows is
 * taken as it grows, and nothing is ever taken that is not on screen.
 */
export function covered(drawn: readonly Part[], target: readonly Part[]): Part[] {
  return meet(drawn, target);
}
