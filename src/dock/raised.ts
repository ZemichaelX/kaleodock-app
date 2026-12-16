import type { DockPlacement, PxRect } from "../ipc/core";

type DockEdge = DockPlacement["edge"];

/**
 * What the dock draws beyond its glass, into the room the window keeps for
 * magnified icons. The core clips the window to the glass and these, so a
 * click in the clear room above the icons reaches the window behind, as on
 * the taskbar (dock.rs, `Raised`).
 */

/** A box in the page's CSS pixels, from the window's top left. */
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** A magnified box counts once it is this much bigger than at rest. */
export const RAISED_FROM = 1.001;

/** CSS px added round each box: antialiased edges, and the little a spring
 * moves between a frame's report and the core's clip. */
const PAD = 1;

/**
 * Boxes are rounded outward to this many physical px, so a spring that
 * settles moves the shape a few times, not on every frame.
 */
const GRID = 2;

/**
 * The box a slot at rest (`slot`) covers at `scale`, growing away from the
 * screen edge `edge` (as Apps.css's transform-origin has it) and centred
 * along the dock.
 */
export function grownBox(slot: Box, scale: number, edge: DockEdge): Box {
  const width = (slot.right - slot.left) * scale;
  const height = (slot.bottom - slot.top) * scale;
  const x = (slot.left + slot.right) / 2;
  const y = (slot.top + slot.bottom) / 2;
  switch (edge) {
    case "bottom":
      return {
        left: x - width / 2,
        right: x + width / 2,
        top: slot.bottom - height,
        bottom: slot.bottom,
      };
    case "top":
      return {
        left: x - width / 2,
        right: x + width / 2,
        top: slot.top,
        bottom: slot.top + height,
      };
    case "left":
      return {
        left: slot.left,
        right: slot.left + width,
        top: y - height / 2,
        bottom: y + height / 2,
      };
    case "right":
      return {
        left: slot.right - width,
        right: slot.right,
        top: y - height / 2,
        bottom: y + height / 2,
      };
  }
}

/**
 * `box` in physical pixels (`ratio` per CSS px), padded and rounded
 * outward to the grid.
 */
export function toPxRect(box: Box, ratio: number): PxRect {
  const down = (value: number) => Math.floor(value / GRID) * GRID;
  const up = (value: number) => Math.ceil(value / GRID) * GRID;
  const left = down((box.left - PAD) * ratio);
  const top = down((box.top - PAD) * ratio);
  const right = up((box.right + PAD) * ratio);
  const bottom = up((box.bottom + PAD) * ratio);
  return { x: left, y: top, width: right - left, height: bottom - top };
}

function same(a: readonly PxRect[], b: readonly PxRect[]): boolean {
  return (
    a.length === b.length &&
    a.every((rect, i) => {
      const other = b[i];
      return other?.x === rect.x && other.y === rect.y && other.width === rect.width && other.height === rect.height;
    })
  );
}

export interface RaisedReporter {
  /** The magnified icons now, in CSS px; empty when none is. */
  icons: (boxes: readonly Box[]) => void;
  /** A drag lifts something into the room (`true`) or has landed. */
  lifted: (on: boolean) => void;
}

/**
 * Sends what is raised to the core (`send`, physical pixels at `ratio()`),
 * only when it changed: a pointer at rest on the dock sends nothing.
 */
export function raisedReporter(send: (lifted: boolean, icons: PxRect[]) => void, ratio: () => number): RaisedReporter {
  let lifted = false;
  let icons: PxRect[] = [];
  return {
    icons: (boxes) => {
      const next = boxes
        .filter((box) => box.right > box.left && box.bottom > box.top)
        .map((box) => toPxRect(box, ratio()));
      if (same(next, icons)) return;
      icons = next;
      send(lifted, icons);
    },
    lifted: (on) => {
      if (on === lifted) return;
      lifted = on;
      send(lifted, icons);
    },
  };
}
