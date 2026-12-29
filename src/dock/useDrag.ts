import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent, RefObject } from "react";
import type { AppDragEnd, DockAppInfo, DockCore } from "../ipc/core";
import { clampCentre, dropIndex, gaps, movedLabel, onDock, pastThreshold } from "./drag";
import type { Slot } from "./drag";
import type { DragMotion } from "./useMagnify";

/** A press on an app that may become a drag. */
interface Press {
  key: string;
  pointerId: number;
  x: number;
  y: number;
}

/**
 * A drag in progress. `grab`: where the pointer holds the slot, from its
 * start. `away`: the pointer is off the dock.
 */
interface Dragging {
  key: string;
  pointerId: number;
  grab: number;
  to: number;
  away: boolean;
}

interface Options {
  core: DockCore;
  list: RefObject<HTMLUListElement | null>;
  vertical: boolean;
  apps: readonly DockAppInfo[];
  /** Puts the app at its new place in the list now; the core confirms. */
  move: (key: string, to: number) => void;
  setDrag: (drag: DragMotion | null) => void;
  carry: (from: ReadonlyMap<string, number>) => void;
  /** A drag began: previews and the like close. */
  onStart: () => void;
}

export interface Drag {
  onPointerDown: (event: PointerEvent<HTMLUListElement>) => void;
  onPointerMove: (event: PointerEvent<HTMLUListElement>) => void;
  onPointerUp: (event: PointerEvent<HTMLUListElement>) => void;
  /** The pointer left the apps with the button still down: a drag. */
  onPointerLeave: (event: PointerEvent<HTMLUListElement>) => void;
  onLostPointerCapture: () => void;
  onClickCapture: (event: MouseEvent<HTMLUListElement>) => void;
  /** Alt+Shift+arrow: moves the focused app. True if the key was taken. */
  onKeyDown: (event: KeyboardEvent<HTMLUListElement>) => boolean;
  /** What Narrator says after a keyboard move. */
  announcement: string;
}

/** The slot of an app dragged in from Edit dock's panel (useIncoming.ts). */
export const INCOMING_SLOT = "incoming";

/** The dock's own slots: no app, so nothing to drag, nor a place to drop one. */
const OWN = new Set(["start", "search", "more", INCOMING_SLOT]);

/** The app slots at rest, along the dock. */
export function readSlots(list: HTMLElement, vertical: boolean): Slot[] {
  return [...list.querySelectorAll<HTMLElement>("li[data-slot]")]
    .filter((slot) => !OWN.has(slot.dataset.slot ?? ""))
    .map((slot) => ({
      key: slot.dataset.slot ?? "",
      start: vertical ? slot.offsetTop : slot.offsetLeft,
      size: vertical ? slot.offsetHeight : slot.offsetWidth,
    }));
}

/** The pointer is over the dock: along the glass, and within the dock window across it. */
function overDock(list: HTMLElement, event: { clientX: number; clientY: number }, vertical: boolean): boolean {
  const glass = list.parentElement?.getBoundingClientRect();
  if (!glass) return false;
  const view = { width: window.innerWidth, height: window.innerHeight };
  return onDock({ x: event.clientX, y: event.clientY }, glass, view, vertical);
}

/** Where each app slot is drawn now (transforms included), along the dock. */
export function drawnAt(list: HTMLElement, vertical: boolean): Map<string, number> {
  const box = list.getBoundingClientRect();
  const drawn = new Map<string, number>();
  for (const slot of list.querySelectorAll<HTMLElement>("li[data-slot]")) {
    const rect = slot.getBoundingClientRect();
    drawn.set(slot.dataset.slot ?? "", vertical ? rect.top - box.top : rect.left - box.left);
  }
  return drawn;
}

/**
 * Drag to reorder, as on the Windows 11 taskbar: a press that moves past
 * Windows' drag threshold picks the app up, the neighbours slide apart to
 * show where it will land, and releasing on the dock puts it there. Esc,
 * or releasing off the dock, puts it back. Start stays first. Alt+Shift+
 * arrow moves the focused app one place.
 */
export function useDrag({ core, list: listRef, vertical, apps, move, setDrag, carry, onStart }: Options): Drag {
  const threshold = useRef(4);
  const press = useRef<Press | null>(null);
  const dragging = useRef<Dragging | null>(null);
  const suppressClick = useRef(false);
  /** Where the slots were drawn before a move, to spring from. */
  const pending = useRef<Map<string, number> | null>(null);
  const refocus = useRef<string | null>(null);
  const [announcement, setAnnouncement] = useState("");
  const followFrame = useRef(0);

  /**
   * Off the dock the core shows the icon by the pointer; this tells it,
   * once a frame at most, that the pointer moved (`key`) or came back
   * (`null`), and it reads the pointer itself.
   */
  const follow = useCallback(
    (key: string | null) => {
      cancelAnimationFrame(followFrame.current);
      if (key === null) {
        void core.dragOutside(null);
        return;
      }
      followFrame.current = requestAnimationFrame(() => {
        void core.dragOutside(key);
      });
    },
    [core],
  );

  useEffect(() => {
    let live = true;
    void core.getDragThreshold().then((px) => {
      if (live) threshold.current = px;
    });
    return () => {
      live = false;
    };
  }, [core]);

  const along = useCallback(
    (event: { clientX: number; clientY: number }) => {
      const box = listRef.current?.getBoundingClientRect();
      if (!box) return 0;
      return vertical ? event.clientY - box.top : event.clientX - box.left;
    },
    [listRef, vertical],
  );

  /** Ends the drag: moves the app (optimistically) or springs it back. */
  const finish = useCallback(
    (end: AppDragEnd) => {
      const drag = dragging.current;
      const element = listRef.current;
      if (!drag || !element) return;
      dragging.current = null;
      // The core takes the icon by the pointer away as the drag ends.
      cancelAnimationFrame(followFrame.current);
      if (element.hasPointerCapture(drag.pointerId)) element.releasePointerCapture(drag.pointerId);
      const from = apps.findIndex((app) => app.key === drag.key);
      if (end.kind === "dropped" && from >= 0 && end.to !== from) {
        pending.current = drawnAt(element, vertical);
        move(drag.key, end.to);
      } else {
        setDrag(null);
      }
      void core.dragApp(drag.key, end);
    },
    [apps, core, listRef, move, setDrag, vertical],
  );

  const update = useCallback(
    (event: { clientX: number; clientY: number }) => {
      const drag = dragging.current;
      const element = listRef.current;
      if (!drag || !element) return;
      const slots = readSlots(element, vertical);
      const slot = slots.find((candidate) => candidate.key === drag.key);
      if (!slot) {
        finish({ kind: "lost" });
        return;
      }
      // Off the dock (where letting go cancels): the icon shows by the
      // pointer, in the core's window, and its old place stays open.
      const away = !overDock(element, event, vertical);
      if (away) {
        drag.to = slots.indexOf(slot);
        if (!drag.away) setDrag({ key: drag.key, offset: 0, gaps: new Map(), away: true });
        drag.away = true;
        follow(drag.key);
        return;
      }
      if (drag.away) {
        drag.away = false;
        follow(null);
      }
      // The drop place follows the pointer (past the last app is the last
      // place); the icon itself stays between the first and last places.
      const held = along(event) - drag.grab + slot.size / 2;
      drag.to = dropIndex(slots, drag.key, held);
      const centre = clampCentre(slots, held);
      const [first, second] = slots;
      const pitch = first && second ? second.start - first.start : slot.size;
      setDrag({
        key: drag.key,
        offset: centre - slot.size / 2 - slot.start,
        gaps: gaps(slots, drag.key, drag.to, pitch),
        away: false,
      });
    },
    [along, finish, follow, listRef, setDrag, vertical],
  );

  const begin = useCallback(
    (event: PointerEvent<HTMLUListElement>, from: Press) => {
      const element = listRef.current;
      const slot = element && readSlots(element, vertical).find((candidate) => candidate.key === from.key);
      if (!element || !slot) return;
      element.setPointerCapture(event.pointerId);
      dragging.current = {
        key: from.key,
        pointerId: event.pointerId,
        grab: along({ clientX: from.x, clientY: from.y }) - slot.start,
        to: apps.findIndex((app) => app.key === from.key),
        away: false,
      };
      suppressClick.current = true;
      onStart();
      void core.dragStarted();
      update(event);
    },
    [along, apps, core, listRef, onStart, update, vertical],
  );

  const onPointerDown = useCallback((event: PointerEvent<HTMLUListElement>) => {
    suppressClick.current = false;
    press.current = null;
    if (event.button !== 0 || !(event.target instanceof Element)) return;
    const key = event.target.closest<HTMLElement>("li[data-slot]")?.dataset.slot;
    if (!key || OWN.has(key)) return;
    press.current = {
      key,
      pointerId: event.pointerId,
      x: event.clientX,
      y: event.clientY,
    };
  }, []);

  const onPointerMove = useCallback(
    (event: PointerEvent<HTMLUListElement>) => {
      if (dragging.current) {
        update(event);
        return;
      }
      const from = press.current;
      if (from?.pointerId !== event.pointerId || (event.buttons & 1) === 0) return;
      const css = threshold.current / (window.devicePixelRatio || 1);
      if (pastThreshold(event.clientX - from.x, event.clientY - from.y, css)) {
        press.current = null;
        begin(event, from);
      }
    },
    [begin, update],
  );

  const onPointerUp = useCallback(
    (event: PointerEvent<HTMLUListElement>) => {
      press.current = null;
      const drag = dragging.current;
      const element = listRef.current;
      if (!drag || !element) return;
      // The app goes where it was let go: the release's own place counts,
      // in case the last moves before it were never handled.
      update(event);
      if (dragging.current !== drag) return;
      finish(overDock(element, event, vertical) ? { kind: "dropped", to: drag.to } : { kind: "outside" });
    },
    [finish, listRef, update, vertical],
  );

  // A press that leaves the apps before a move inside them passed the
  // threshold (a quick flick, or one big jump of the pointer) is a drag
  // too, as on the taskbar: it has left its slot. The capture then keeps
  // the pointer's moves coming here.
  const onPointerLeave = useCallback(
    (event: PointerEvent<HTMLUListElement>) => {
      const from = press.current;
      if (dragging.current || from?.pointerId !== event.pointerId || (event.buttons & 1) === 0) return;
      press.current = null;
      begin(event, from);
    },
    [begin],
  );

  const onLostPointerCapture = useCallback(() => {
    finish({ kind: "lost" });
  }, [finish]);

  // A press that became a drag is not also a click.
  const onClickCapture = useCallback((event: MouseEvent<HTMLUListElement>) => {
    // Enter's or Space's own (no detail) goes through: a drag's click may never come.
    if (!suppressClick.current || event.detail === 0) return;
    suppressClick.current = false;
    event.preventDefault();
    event.stopPropagation();
  }, []);

  useEffect(() => {
    let live = true;
    let stop: (() => void) | undefined;
    void core
      .onDragEscape(() => {
        finish({ kind: "escape" });
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    return () => {
      live = false;
      stop?.();
    };
  }, [core, finish]);

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLUListElement>) => {
      const back = vertical ? "ArrowUp" : "ArrowLeft";
      const ahead = vertical ? "ArrowDown" : "ArrowRight";
      if (!event.altKey || !event.shiftKey || (event.key !== back && event.key !== ahead)) return false;
      event.preventDefault();
      event.stopPropagation();
      const element = event.currentTarget;
      // Moving an app is keyboard use: its focus ring shows.
      element.dataset.keys = "";
      const focused = document.activeElement;
      const key =
        focused instanceof HTMLElement ? focused.closest<HTMLElement>("li[data-slot]")?.dataset.slot : undefined;
      const from = apps.findIndex((app) => app.key === key);
      const app = apps[from];
      if (!key || !app) return true;
      // Not behind "More apps", where its focus would be lost.
      const last = readSlots(element, vertical).length - 1;
      const to = Math.min(last, Math.max(0, from + (event.key === ahead ? 1 : -1)));
      if (to !== from) {
        pending.current = drawnAt(element, vertical);
        refocus.current = key;
        move(key, to);
      }
      setAnnouncement(movedLabel(app.name, to, apps.length));
      void core.dragApp(key, { kind: "keyboard", to });
      return true;
    },
    [apps, core, move, vertical],
  );

  // After a move is drawn: every slot springs from where it was drawn to
  // its new place, and a keyboard-moved app keeps the focus.
  useLayoutEffect(() => {
    const element = listRef.current;
    const before = pending.current;
    if (!element) return;
    if (dragging.current && !apps.some((app) => app.key === dragging.current?.key)) finish({ kind: "lost" });
    if (!before) return;
    pending.current = null;
    const from = new Map<string, number>();
    for (const slot of readSlots(element, vertical)) {
      const drawn = before.get(slot.key);
      if (drawn !== undefined) from.set(slot.key, drawn - slot.start);
    }
    carry(from);
    const key = refocus.current;
    refocus.current = null;
    const button = key ? element.querySelector<HTMLButtonElement>(`li[data-slot="${CSS.escape(key)}"] button`) : null;
    if (button) {
      // Moving the node can blur it, which ends keyboard mode: both come back.
      const shown = button.closest<HTMLElement>("ul");
      if (shown) shown.dataset.keys = "";
      button.focus();
    }
  }, [apps, carry, finish, listRef, vertical]);

  return {
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onPointerLeave,
    onLostPointerCapture,
    onClickCapture,
    onKeyDown,
    announcement,
  };
}
