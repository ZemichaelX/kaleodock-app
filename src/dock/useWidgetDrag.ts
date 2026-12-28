import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent, RefObject } from "react";
import { SLIDE_MS } from "./magnify";
import { dropAmong, movedLabel, onDock, pastThreshold } from "./drag";
import type { Slot } from "./drag";
import type { Editing } from "./editing";

/** To its new place in the time the apps take (magnify.ts). */
const SLIDE = { duration: SLIDE_MS, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)" };

interface Named {
  id: number;
  name: string;
}

interface Options {
  editing: Editing;
  list: RefObject<HTMLElement | null>;
  vertical: boolean;
  reduced: boolean;
  /** The dock's widgets, in order. */
  widgets: readonly Named[];
  /** Shows a widget at its new place at once; the core's list confirms it. */
  move: (id: number, to: number) => void;
}

interface Dragging {
  id: string;
  pointerId: number;
  /** From the pointer to the tile's near end. */
  grab: number;
  /** As they stood when it began. */
  slots: readonly Slot[];
  /** The tiles are zoomed with the dock, what moves them is not. */
  zoom: number;
  gap: number;
  to: number;
}

/** The tiles that show, one behind the other. */
export function tilesOf(list: HTMLElement | null): HTMLElement[] {
  return [...(list?.querySelectorAll<HTMLElement>(":scope > .dock-w[data-widget-id]:not([data-dropped])") ?? [])];
}

/** Where they stand now, along the dock in the page's CSS px. */
export function widgetSlots(list: HTMLElement | null, vertical: boolean): Slot[] {
  return tilesOf(list).map((tile) => {
    const box = tile.getBoundingClientRect();
    return {
      key: tile.dataset.widgetId ?? "",
      start: vertical ? box.top : box.left,
      size: vertical ? box.height : box.width,
    };
  });
}

/** How far `element` is zoomed: the widgets and the tray are, with the dock's size. */
export const zoomOf = (element: Element): number =>
  (element as { currentCSSZoom?: number }).currentCSSZoom ?? (parseFloat(getComputedStyle(element).zoom) || 1);

/**
 * While the dock is edited its widgets are dragged to a new place as its
 * apps are (useDrag.ts): past Windows' threshold the tile follows the
 * pointer, the others move apart, and letting go on the dock puts it there.
 * Esc, or letting go off the dock, puts it back. Alt+Shift+arrow moves the
 * focused one.
 */
export function useWidgetDrag({ editing, list: listRef, vertical, reduced, widgets, move }: Options) {
  const press = useRef<{ id: string; pointerId: number; x: number; y: number } | null>(null);
  const dragging = useRef<Dragging | null>(null);
  const suppressClick = useRef(false);
  const threshold = useRef(4);
  /** Where the tiles were drawn before a move, to come from. */
  const drawn = useRef<Map<string, number> | null>(null);
  const refocus = useRef<string | null>(null);
  const [announcement, setAnnouncement] = useState("");

  useEffect(() => {
    let live = true;
    void editing?.getDragThreshold().then((px) => {
      if (live) threshold.current = px;
    });
    return () => {
      live = false;
    };
  }, [editing]);

  /** The next change of the tiles is drawn as a move from where they are. */
  const carry = useCallback(() => {
    drawn.current = new Map(widgetSlots(listRef.current, vertical).map(({ key, start }) => [key, start]));
  }, [listRef, vertical]);

  const slide = useCallback(() => {
    const before = drawn.current;
    const element = listRef.current;
    drawn.current = null;
    if (!before || !element || reduced) return;
    const zoom = zoomOf(element);
    const at = new Map(widgetSlots(element, vertical).map(({ key, start }) => [key, start]));
    for (const tile of tilesOf(element)) {
      const key = tile.dataset.widgetId ?? "";
      const off = ((before.get(key) ?? at.get(key) ?? 0) - (at.get(key) ?? 0)) / zoom;
      if (Math.abs(off) < 0.5 || typeof tile.animate !== "function") continue;
      tile.animate([{ transform: `translate${vertical ? "Y" : "X"}(${String(off)}px)` }, { transform: "none" }], SLIDE);
    }
  }, [listRef, reduced, vertical]);

  useLayoutEffect(() => {
    slide();
    const element = listRef.current;
    const focus = refocus.current;
    refocus.current = null;
    if (focus) tilesOf(element).find((tile) => tile.dataset.widgetId === focus)?.focus();
  });

  const finish = useCallback(
    (to: number | null) => {
      const drag = dragging.current;
      const element = listRef.current;
      if (!drag) return;
      dragging.current = null;
      carry();
      for (const tile of tilesOf(element)) {
        tile.style.transform = "";
        delete tile.dataset.dragging;
      }
      if (element) {
        delete element.dataset.moving;
        if (element.hasPointerCapture(drag.pointerId)) element.releasePointerCapture(drag.pointerId);
      }
      const from = drag.slots.findIndex(({ key }) => key === drag.id);
      const moves = to !== null && to !== from;
      if (moves) move(Number(drag.id), to);
      else slide();
      editing?.moveWidget(Number(drag.id), moves ? to : null);
    },
    [carry, editing, listRef, move, slide],
  );

  const update = useCallback(
    (event: { clientX: number; clientY: number }): boolean => {
      const drag = dragging.current;
      const element = listRef.current;
      const glass = element?.parentElement?.getBoundingClientRect();
      const own = drag?.slots.find(({ key }) => key === drag.id);
      const first = drag?.slots[0];
      const last = drag?.slots.at(-1);
      if (!drag || !element || !glass || !own || !first || !last) return false;
      const view = { width: window.innerWidth, height: window.innerHeight };
      const over = onDock({ x: event.clientX, y: event.clientY }, glass, view, vertical);
      const from = drag.slots.indexOf(own);
      const pointed = (vertical ? event.clientY : event.clientX) - drag.grab;
      const start = over ? Math.min(last.start + last.size - own.size, Math.max(first.start, pointed)) : own.start;
      drag.to = over ? dropAmong(drag.slots, drag.id, pointed) : from;
      for (const tile of tilesOf(element)) {
        const key = tile.dataset.widgetId ?? "";
        const at = drag.slots.findIndex((slot) => slot.key === key);
        let off = 0;
        if (key === drag.id) off = start - own.start;
        else if (from < at && at <= drag.to) off = -(own.size + drag.gap);
        else if (drag.to <= at && at < from) off = own.size + drag.gap;
        tile.style.transform = off === 0 ? "" : `translate${vertical ? "Y" : "X"}(${String(off / drag.zoom)}px)`;
      }
      return over;
    },
    [listRef, vertical],
  );

  const begin = useCallback(
    (event: PointerEvent<HTMLElement>) => {
      const from = press.current;
      const element = listRef.current;
      press.current = null;
      if (!from || !element || !editing) return;
      const slots = widgetSlots(element, vertical);
      const own = slots.find(({ key }) => key === from.id);
      const [first, second] = slots;
      if (!own) return;
      element.setPointerCapture(event.pointerId);
      suppressClick.current = true;
      dragging.current = {
        id: from.id,
        pointerId: event.pointerId,
        grab: (vertical ? from.y : from.x) - own.start,
        slots,
        zoom: zoomOf(element),
        gap: first && second ? second.start - first.start - first.size : 0,
        to: slots.indexOf(own),
      };
      element.dataset.moving = "";
      const tile = tilesOf(element).find(({ dataset }) => dataset.widgetId === from.id);
      if (tile) tile.dataset.dragging = "";
      void editing.dragStarted();
      update(event);
    },
    [editing, listRef, update, vertical],
  );

  useEffect(() => {
    if (!editing) return undefined;
    let live = true;
    let stop: (() => void) | undefined;
    void editing
      .onDragEscape(() => {
        finish(null);
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [editing, finish]);

  // The panel closed, or the widget went, in the middle of one.
  useEffect(() => {
    const drag = dragging.current;
    if (drag && (!editing || !widgets.some(({ id }) => String(id) === drag.id))) finish(null);
  }, [editing, widgets, finish]);

  const held = (event: PointerEvent<HTMLElement>) =>
    press.current?.pointerId === event.pointerId && (event.buttons & 1) !== 0;

  const handlers = {
    onPointerDown: (event: PointerEvent<HTMLElement>) => {
      suppressClick.current = false;
      press.current = null;
      if (event.button !== 0 || !(event.target instanceof Element)) return;
      const id = event.target.closest<HTMLElement>("[data-widget-id]")?.dataset.widgetId;
      if (id) press.current = { id, pointerId: event.pointerId, x: event.clientX, y: event.clientY };
    },
    onPointerMove: (event: PointerEvent<HTMLElement>) => {
      if (dragging.current) {
        update(event);
        return;
      }
      const from = press.current;
      if (!from || !held(event)) return;
      const css = threshold.current / (window.devicePixelRatio || 1);
      if (pastThreshold(event.clientX - from.x, event.clientY - from.y, css)) begin(event);
    },
    onPointerUp: (event: PointerEvent<HTMLElement>) => {
      press.current = null;
      if (!dragging.current) return;
      const over = update(event);
      finish(over ? dragging.current.to : null);
    },
    // A quick flick leaves the tiles before a move inside them says so.
    onPointerLeave: (event: PointerEvent<HTMLElement>) => {
      if (!dragging.current && held(event)) begin(event);
    },
    onLostPointerCapture: () => {
      finish(null);
    },
    // A press that became a drag is not also a click on its minus.
    onClickCapture: (event: MouseEvent<HTMLElement>) => {
      // Enter's or Space's own (no detail) goes through: a drag's click may never come.
      if (!suppressClick.current || event.detail === 0) return;
      suppressClick.current = false;
      event.preventDefault();
      event.stopPropagation();
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      const back = vertical ? "ArrowUp" : "ArrowLeft";
      const ahead = vertical ? "ArrowDown" : "ArrowRight";
      if (!event.altKey || !event.shiftKey || (event.key !== back && event.key !== ahead)) return;
      event.preventDefault();
      event.stopPropagation();
      const target = event.target instanceof Element ? event.target : null;
      const id = target?.closest<HTMLElement>("[data-widget-id]")?.dataset.widgetId;
      const all = tilesOf(listRef.current);
      const from = all.findIndex((tile) => tile.dataset.widgetId === id);
      const widget = widgets.find((one) => String(one.id) === id);
      if (from < 0 || !widget || dragging.current) return;
      // Not behind the "+3" tile, where its focus would be lost.
      const to = Math.min(all.length - 1, Math.max(0, from + (event.key === ahead ? 1 : -1)));
      setAnnouncement(movedLabel(widget.name, to, all.length));
      if (to === from) return;
      carry();
      refocus.current = id ?? null;
      move(widget.id, to);
      editing?.moveWidget(widget.id, to);
    },
  };
  return { handlers: editing ? handlers : undefined, announcement, carry };
}
