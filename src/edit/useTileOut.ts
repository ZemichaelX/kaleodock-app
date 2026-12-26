import { useCallback, useEffect, useRef, useState } from "react";
import type { MouseEvent, PointerEvent } from "react";
import { pastThreshold } from "../dock/drag";

/** What a drag of a tile out of the panel tells: where the pointer is, in the page's CSS px, and how it ended. */
export interface TileOut<Tile> {
  moved: (tile: Tile, x: number, y: number) => void;
  dropped: (tile: Tile, x: number, y: number) => void;
  /** Esc, or the pointer was taken away: nothing changes. */
  cancelled: () => void;
}

interface Held<Tile> {
  tile: Tile;
  pointerId: number;
  x: number;
  y: number;
  /** It moved past Windows' drag threshold. */
  dragging: boolean;
}

/** How far a press may move and stay one, in CSS px: Windows' own is 4. */
const THRESHOLD = 4;

/**
 * Drags one of the panel's tiles. The panel keeps the pointer while the
 * button is down, also outside its window, and tells where it is; the dock
 * shows where the tile would land.
 */
export function useTileOut<Tile>(out: TileOut<Tile> | undefined) {
  const held = useRef<Held<Tile> | null>(null);
  const wasDrag = useRef(false);
  /** What is dragged, by the pointer in the card. */
  const [ghost, setGhost] = useState<{ tile: Tile; x: number; y: number } | null>(null);

  const end = useCallback(() => {
    const was = held.current;
    held.current = null;
    setGhost(null);
    return was?.dragging ? was : null;
  }, []);

  /** Ends a drag without a drop; false when nothing is dragged. */
  const cancel = useCallback(() => {
    if (!end()) return false;
    out?.cancelled();
    return true;
  }, [end, out]);

  // The panel can close in the middle of one.
  const last = useRef(cancel);
  useEffect(() => {
    last.current = cancel;
  }, [cancel]);
  useEffect(() => () => void last.current(), []);

  const of = (tile: Tile) => ({
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      wasDrag.current = false;
      if (event.button !== 0 || !out) return;
      held.current = { tile, pointerId: event.pointerId, x: event.clientX, y: event.clientY, dragging: false };
      // Now, not at the first move: a quick one is outside the window by then.
      event.currentTarget.setPointerCapture(event.pointerId);
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      const now = held.current;
      if (now?.pointerId !== event.pointerId) return;
      if (!now.dragging && !pastThreshold(event.clientX - now.x, event.clientY - now.y, THRESHOLD)) return;
      now.dragging = true;
      wasDrag.current = true;
      const card = event.currentTarget.closest(".cc")?.getBoundingClientRect();
      setGhost({ tile, x: event.clientX - (card?.left ?? 0), y: event.clientY - (card?.top ?? 0) });
      out?.moved(tile, event.clientX, event.clientY);
    },
    onPointerUp: (event: PointerEvent<HTMLElement>) => {
      if (held.current?.pointerId === event.pointerId && end()) out?.dropped(tile, event.clientX, event.clientY);
    },
    onLostPointerCapture: () => {
      cancel();
    },
    // A press that became a drag is not also a click.
    onClickCapture: (event: MouseEvent<HTMLElement>) => {
      if (!wasDrag.current) return;
      wasDrag.current = false;
      event.preventDefault();
      event.stopPropagation();
    },
  });
  return { of, ghost, cancel };
}
