// Dragging other apps' icons between the dock and Hidden icons (Figma
// 834:40816). They are two windows: the one where the drag began keeps the
// pointer and tells the core where it is; the core tells the other window
// when the pointer is over it (`onIconDragged`), and that window draws the
// icon and its place and says which place (`iconDropSlot`). On release
// the core puts the icon where the window under the pointer showed it.
import { useEffect, useRef, useState } from "react";
import type { MouseEvent, PointerEvent } from "react";
import type { IconDragOver, IconSlot, IconWindow, MirroredIcon } from "../ipc/core";
import { pastThreshold } from "../dock/drag";

/** What a window asks of the core to drag icons. */
export interface IconDragCore {
  /** The pointer at `x`, `y` physical px in `from`; says which window it is over. */
  dragTrayIcon: (id: number, from: IconWindow, x: number, y: number) => Promise<IconWindow | null>;
  /** This window shows the icon dragged from the other one would land at `slot`. */
  iconDropSlot: (slot: IconSlot | null) => Promise<void>;
  /** The drag ended at `x`, `y` in `from`; `own` is where it lands if that is over `from`. */
  endTrayIconDrag: (id: number, from: IconWindow, x: number, y: number, own: IconSlot | null) => Promise<void>;
  /** An icon dragged from the other window is over this one, or left (`null`). */
  onIconDragged: (listener: (over: IconDragOver | null) => void) => Promise<() => void>;
}

/** Windows' drag threshold at 100% scale (SM_CXDRAG), in physical px. */
const DRAG_THRESHOLD_PX = 4;
/** A point no window has: a drag cancelled with Esc ends there. */
const NOWHERE = -1_000_000;
/** How long a dropped icon is drawn in its new place before the core's list comes. */
const LANDING_MS = 1000;

export interface IconDrag {
  /** The icon dragged from here or coming in from the other window. */
  dragged: number | null;
  /** The drag began in this window. */
  own: boolean;
  /** Where it would land, as this window shows it; `null`: not over this window. */
  slot: IconSlot | null;
  /** The pointer in this window (CSS px), where the dragged icon is drawn. */
  ghost: { x: number; y: number } | null;
  /** Dropped here: drawn in its new place until the core's list comes. */
  landed: { id: number; slot: IconSlot } | null;
  handlers: {
    onPointerDown: (event: PointerEvent<HTMLElement>) => void;
    onPointerMove: (event: PointerEvent<HTMLElement>) => void;
    onPointerUp: (event: PointerEvent<HTMLElement>) => void;
    onLostPointerCapture: () => void;
    onClickCapture: (event: MouseEvent<HTMLElement>) => void;
  };
}

interface Options {
  window: IconWindow;
  core: IconDragCore;
  icons: readonly MirroredIcon[] | null;
  /** Where icon `dragged` would land with the pointer at `x`, `y` (CSS px in this window), or nowhere. */
  slotAt: (x: number, y: number, dragged: number) => IconSlot | null;
  /** Whether `x`, `y` is on what this window draws; the whole page by itself. */
  inside?: (x: number, y: number) => boolean;
  /** A drag of one of this window's icons began. */
  onStart?: (id: number) => void;
}

interface State {
  dragged: number | null;
  own: boolean;
  slot: IconSlot | null;
  ghost: { x: number; y: number } | null;
}

const IDLE: State = { dragged: null, own: false, slot: null, ghost: null };

const same = (a: IconSlot | null, b: IconSlot | null) => a?.hidden === b?.hidden && a?.index === b?.index;

/** The icon's id from the element pressed: `data-icon-id` on its button. */
function iconAt(target: EventTarget | null): number | null {
  if (!(target instanceof Element)) return null;
  const id = target.closest<HTMLElement>("[data-icon-id]")?.dataset.iconId;
  return id === undefined ? null : Number(id);
}

const inPage = (x: number, y: number) => x >= 0 && y >= 0 && x < window.innerWidth && y < window.innerHeight;

export function useIconDrag({ window: here, core, icons, slotAt, inside = inPage, onStart }: Options): IconDrag {
  const [state, setState] = useState<State>(IDLE);
  // A landing holds until the core's next list (a new `icons`) or a second.
  const [landed, setLanded] = useState<{
    id: number;
    slot: IconSlot;
    icons: readonly MirroredIcon[] | null;
  } | null>(null);
  const press = useRef<{ id: number; pointerId: number; x: number; y: number } | null>(null);
  const drag = useRef<{ id: number; x: number; y: number; over: IconWindow | null; frame: number } | null>(null);
  const suppressClick = useRef(false);
  const latest = useRef({ slotAt, inside, onStart });
  useEffect(() => {
    latest.current = { slotAt, inside, onStart };
  });
  const other: IconWindow = here === "dock" ? "hidden" : "dock";

  useEffect(() => {
    if (!landed) return;
    const timer = window.setTimeout(() => {
      setLanded(null);
    }, LANDING_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [landed]);

  // An icon dragged from the other window, over this one.
  useEffect(() => {
    let active = true;
    let shown: IconSlot | null = null;
    let stop: (() => void) | undefined;
    void core
      .onIconDragged((over) => {
        if (!active || drag.current) return;
        const scale = window.devicePixelRatio || 1;
        if (over?.window !== here) {
          if (shown !== null) void core.iconDropSlot(null);
          shown = null;
          setState(IDLE);
          return;
        }
        const x = over.x / scale;
        const y = over.y / scale;
        const slot = latest.current.slotAt(x, y, over.id);
        if (!same(slot, shown)) void core.iconDropSlot(slot);
        shown = slot;
        setState({ dragged: over.id, own: false, slot, ghost: { x, y } });
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    return () => {
      active = false;
      stop?.();
    };
  }, [core, here]);

  const show = () => {
    const current = drag.current;
    if (!current) return;
    current.frame = 0;
    const inside = latest.current.inside(current.x, current.y);
    const over = inside && current.over !== other;
    setState({
      dragged: current.id,
      own: true,
      slot: over ? latest.current.slotAt(current.x, current.y, current.id) : null,
      ghost: over ? { x: current.x, y: current.y } : null,
    });
    const scale = window.devicePixelRatio || 1;
    const id = current.id;
    void core.dragTrayIcon(id, here, Math.round(current.x * scale), Math.round(current.y * scale)).then((over) => {
      if (drag.current?.id === id && drag.current.over !== over) {
        drag.current.over = over;
        schedule();
      }
    });
  };

  const schedule = () => {
    const current = drag.current;
    if (current?.frame === 0) current.frame = requestAnimationFrame(show);
  };

  const finish = (cancelled: boolean) => {
    const current = drag.current;
    press.current = null;
    if (!current) return;
    drag.current = null;
    cancelAnimationFrame(current.frame);
    suppressClick.current = true;
    const inside = latest.current.inside(current.x, current.y);
    const own = !cancelled && inside && current.over !== other ? latest.current.slotAt(current.x, current.y, current.id) : null;
    const scale = window.devicePixelRatio || 1;
    const x = cancelled ? NOWHERE : Math.round(current.x * scale);
    const y = cancelled ? NOWHERE : Math.round(current.y * scale);
    void core.endTrayIconDrag(current.id, here, x, y, own);
    if (own) setLanded({ id: current.id, slot: own, icons });
    setState(IDLE);
  };

  // Esc while dragging puts the icon back.
  useEffect(() => {
    if (!state.own) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      finish(true);
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
    };
  });

  const onPointerDown = (event: PointerEvent<HTMLElement>) => {
    suppressClick.current = false;
    press.current = null;
    if (event.button !== 0) return;
    const id = iconAt(event.target);
    if (id === null) return;
    press.current = { id, pointerId: event.pointerId, x: event.clientX, y: event.clientY };
  };

  const onPointerMove = (event: PointerEvent<HTMLElement>) => {
    if (drag.current) {
      drag.current.x = event.clientX;
      drag.current.y = event.clientY;
      schedule();
      return;
    }
    const from = press.current;
    if (from?.pointerId !== event.pointerId || (event.buttons & 1) === 0) return;
    const threshold = DRAG_THRESHOLD_PX / (window.devicePixelRatio || 1);
    if (!pastThreshold(event.clientX - from.x, event.clientY - from.y, threshold)) return;
    press.current = null;
    event.currentTarget.setPointerCapture(event.pointerId);
    latest.current.onStart?.(from.id);
    drag.current = { id: from.id, x: event.clientX, y: event.clientY, over: here, frame: 0 };
    schedule();
  };

  return {
    dragged: state.dragged,
    own: state.own,
    slot: state.slot,
    ghost: state.ghost,
    landed: landed?.icons === icons ? { id: landed.id, slot: landed.slot } : null,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp: () => {
        finish(false);
      },
      onLostPointerCapture: () => {
        finish(false);
      },
      // A press that became a drag is not also a click.
      onClickCapture: (event) => {
        if (!suppressClick.current) return;
        suppressClick.current = false;
        event.preventDefault();
        event.stopPropagation();
      },
    },
  };
}
