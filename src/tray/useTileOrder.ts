// Our tray tiles in the user's order: dragged along the tray, or moved one
// place with Alt+Shift and an arrow (as apps are), shown at once and saved.
import { useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent, PointerEvent, RefObject } from "react";
import type { TrayTile } from "../ipc/core";
import { clampCentre, dropIndex, gaps, movedLabel, pastThreshold, reorder } from "../dock/drag";
import type { Slot } from "../dock/drag";

/** What Narrator calls each tile after a move. */
export const TILE_NAMES: Record<TrayTile, string> = {
  battery: "Battery",
  wifi: "Network",
  sound: "Sound",
  clock: "Clock",
};

/** Windows' drag threshold at 100% scale (SM_CXDRAG), in physical px. */
const DRAG_THRESHOLD_PX = 4;

/**
 * The whole order with the shown tiles in `shown`'s order. A tile the PC
 * has nothing for keeps its place, so it comes back where it was.
 */
export function withShown(order: readonly TrayTile[], shown: readonly TrayTile[]): TrayTile[] {
  const next = [...shown];
  return order.map((tile) => (shown.includes(tile) ? (next.shift() ?? tile) : tile));
}

interface Press {
  tile: TrayTile;
  pointerId: number;
  x: number;
  y: number;
}

interface Dragging {
  tile: TrayTile;
  slots: Slot[];
  /** How far the others slide to open a place: the dragged tile and a gap. */
  pitch: number;
  /** The pointer along the tray when the drag began. */
  from: number;
  /** How far the dragged tile is drawn from its place, in layout px. */
  offset: number;
  to: number;
}

/** What a tile's root element takes from the order. */
export interface SlotProps {
  "data-tile": TrayTile;
  "data-dragging"?: "";
  style?: CSSProperties;
}

export interface TileOrder {
  /** The tiles to draw, in order. */
  shown: TrayTile[];
  slot: (tile: TrayTile) => SlotProps;
  dragging: boolean;
  announcement: string;
  handlers: {
    onPointerDown: (event: PointerEvent<HTMLElement>) => void;
    onPointerMove: (event: PointerEvent<HTMLElement>) => void;
    onPointerUp: (event: PointerEvent<HTMLElement>) => void;
    onLostPointerCapture: () => void;
    onClickCapture: (event: MouseEvent<HTMLElement>) => void;
    onKeyDownCapture: (event: KeyboardEvent<HTMLElement>) => void;
  };
}

const vertical = (element: Element) => getComputedStyle(element).flexDirection === "column";

/** CSS zoom on the tray: rectangles come zoomed, transforms are not. */
const zoomOf = (element: Element) => Number.parseFloat(getComputedStyle(element).zoom) || 1;

function measure(element: HTMLElement, down: boolean): Slot[] {
  const tiles = element.querySelectorAll<HTMLElement>("[data-tile]");
  return Array.from(tiles, (tile) => {
    const rect = tile.getBoundingClientRect();
    return {
      key: tile.dataset.tile ?? "",
      start: down ? rect.top : rect.left,
      size: down ? rect.height : rect.width,
    };
  });
}

/**
 * `order` is all four tiles as saved; `has` says which the PC has. `save`
 * gets the new whole order; `onStart` runs as a drag begins.
 */
export function useTileOrder(
  tray: RefObject<HTMLElement | null>,
  order: readonly TrayTile[],
  has: (tile: TrayTile) => boolean,
  save: (order: TrayTile[]) => void,
  onStart: () => void,
): TileOrder {
  // A move shows at once; the core's next tray (with the saved order)
  // takes over when it comes, as the move was made from an older one.
  const [moved, setMoved] = useState<{
    from: string;
    order: TrayTile[];
  } | null>(null);
  const saved = order.join();
  const current = moved?.from === saved ? moved.order : [...order];
  const shown = current.filter(has);

  const [drag, setDrag] = useState<Dragging | null>(null);
  const [announcement, setAnnouncement] = useState("");
  const press = useRef<Press | null>(null);
  const suppressClick = useRef(false);

  const commit = (next: TrayTile[]) => {
    setMoved({ from: saved, order: next });
    save(next);
  };

  const onPointerDown = (event: PointerEvent<HTMLElement>) => {
    suppressClick.current = false;
    press.current = null;
    if (event.button !== 0 || !(event.target instanceof Element)) return;
    // The volume slider keeps its own drag.
    if (event.target.closest(".sound-slider")) return;
    const tile = event.target.closest<HTMLElement>("[data-tile]")?.dataset.tile as TrayTile | undefined;
    if (!tile) return;
    press.current = {
      tile,
      pointerId: event.pointerId,
      x: event.clientX,
      y: event.clientY,
    };
  };

  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    const element = tray.current;
    if (!element) return;
    const down = vertical(element);
    const along = down ? event.clientY : event.clientX;
    if (drag) {
      const zoom = zoomOf(element);
      const self = drag.slots.find((slot) => slot.key === drag.tile);
      if (!self) return;
      const own = self.start + self.size / 2;
      const at = clampCentre(drag.slots, own + along - drag.from);
      setDrag({
        ...drag,
        offset: (at - own) / zoom,
        to: dropIndex(drag.slots, drag.tile, at),
      });
      return;
    }
    const from = press.current;
    if (from?.pointerId !== event.pointerId || (event.buttons & 1) === 0) return;
    const threshold = DRAG_THRESHOLD_PX / (window.devicePixelRatio || 1);
    if (!pastThreshold(event.clientX - from.x, event.clientY - from.y, threshold)) return;
    press.current = null;
    const slots = measure(element, down);
    const index = slots.findIndex((slot) => slot.key === from.tile);
    const self = slots[index];
    const next = slots[1];
    const first = slots[0];
    if (!self || !next || !first) return;
    const gap = next.start - (first.start + first.size);
    element.setPointerCapture(event.pointerId);
    onStart();
    setDrag({
      tile: from.tile,
      slots,
      pitch: (self.size + gap) / zoomOf(element),
      from: down ? from.y : from.x,
      offset: 0,
      to: index,
    });
  };

  const finish = (drop: boolean) => {
    press.current = null;
    if (!drag) return;
    setDrag(null);
    suppressClick.current = true;
    const from = shown.indexOf(drag.tile);
    if (!drop || drag.to === from) return;
    commit(
      withShown(
        current,
        reorder(
          shown.map((key) => ({ key })),
          drag.tile,
          drag.to,
        ).map((slot) => slot.key),
      ),
    );
    setAnnouncement(movedLabel(TILE_NAMES[drag.tile], drag.to, shown.length));
  };

  const onPointerUp = () => {
    finish(true);
  };

  const onLostPointerCapture = () => {
    finish(true);
  };

  // A press that became a drag is not also a click.
  const onClickCapture = (event: MouseEvent<HTMLElement>) => {
    if (!suppressClick.current) return;
    suppressClick.current = false;
    event.preventDefault();
    event.stopPropagation();
  };

  // Alt+Shift and an arrow moves the focused tile one place. Caught before
  // the volume slider, which takes plain arrows.
  const onKeyDownCapture = (event: KeyboardEvent<HTMLElement>) => {
    if (!event.altKey || !event.shiftKey) return;
    const down = vertical(event.currentTarget);
    const back = down ? "ArrowUp" : "ArrowLeft";
    const ahead = down ? "ArrowDown" : "ArrowRight";
    if (event.key !== back && event.key !== ahead) return;
    const focused = document.activeElement;
    const tile =
      focused instanceof HTMLElement
        ? (focused.closest<HTMLElement>("[data-tile]")?.dataset.tile as TrayTile | undefined)
        : undefined;
    // Another app's icon moves on its own (MirroredIcons).
    if (!tile) return;
    event.preventDefault();
    event.stopPropagation();
    const from = shown.indexOf(tile);
    const to = Math.min(shown.length - 1, Math.max(0, from + (event.key === ahead ? 1 : -1)));
    if (to !== from) {
      commit(
        withShown(
          current,
          reorder(
            shown.map((key) => ({ key })),
            tile,
            to,
          ).map((slot) => slot.key),
        ),
      );
    }
    setAnnouncement(movedLabel(TILE_NAMES[tile], to, shown.length));
  };

  const slide = drag ? gaps(drag.slots, drag.tile, drag.to, drag.pitch) : new Map<string, number>();
  const axis = tray.current && vertical(tray.current) ? "translateY" : "translateX";
  const slot = (tile: TrayTile): SlotProps => {
    if (!drag) return { "data-tile": tile };
    const shift = tile === drag.tile ? drag.offset : (slide.get(tile) ?? 0);
    return {
      "data-tile": tile,
      ...(tile === drag.tile ? { "data-dragging": "" as const } : {}),
      style: { transform: `${axis}(${String(shift)}px)` },
    };
  };

  return {
    shown,
    slot,
    dragging: drag !== null,
    announcement,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp,
      onLostPointerCapture,
      onClickCapture,
      onKeyDownCapture,
    },
  };
}
