import { useEffect, useMemo, useRef } from "react";
import type { DockAppInfo, DockCore, PxRect } from "../ipc/core";

/** A box in CSS px as the dock window's physical pixels, as the core works. */
function toPx(left: number, top: number, right: number, bottom: number): PxRect {
  const px = (css: number) => Math.round(css * window.devicePixelRatio);
  return { x: px(left), y: px(top), width: px(right) - px(left), height: px(bottom) - px(top) };
}

/** An element's box as drawn (magnify's shift included), in physical pixels. */
export function slotPx(slot: Element): PxRect {
  const box = slot.getBoundingClientRect();
  return toPx(box.left, box.top, box.right, box.bottom);
}

/**
 * Where an app's slot rests, in physical pixels: its place in the list's
 * layout, without the shift magnify or a drag draws it with. Menus anchor
 * here, because the icons settle back to rest as a menu opens. The list is
 * the slots' offset parent (see useMagnify).
 */
export function restingSlotPx(button: Element): PxRect {
  const slot = button.closest<HTMLElement>("[data-slot]");
  const list = slot?.offsetParent;
  if (!slot || !list) return slotPx(button);
  const origin = list.getBoundingClientRect();
  const left = origin.left + slot.offsetLeft;
  const top = origin.top + slot.offsetTop;
  return toPx(left, top, left + slot.offsetWidth, top + slot.offsetHeight);
}

/** How long the pointer rests on an app before its previews open. */
export const PREVIEW_DWELL_MS = 400;

export interface PreviewTrigger {
  /** The pointer arrived on an app's slot. */
  enter: (app: DockAppInfo, slot: Element) => void;
  /** The pointer left the slot (the core waits a moment before closing). */
  leave: () => void;
  /** A menu, or the pointer off the dock: no previews now. */
  dismiss: () => void;
  /**
   * A click on an app: no hover previews from this rest. The core closes
   * or toggles any that show once it has decided the click, so nothing is
   * sent here that could arrive after that decision.
   */
  clicked: () => void;
}

/**
 * Opens window previews after the pointer rests on a running app. Once
 * they are open, moving to another running app switches at once.
 */
export function usePreviewTrigger(core: DockCore): PreviewTrigger {
  const timer = useRef<number | undefined>(undefined);
  const open = useRef(false);
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
    },
    [],
  );
  return useMemo(() => {
    const cancel = () => {
      window.clearTimeout(timer.current);
      timer.current = undefined;
    };
    const show = (key: string, slot: Element) => {
      open.current = true;
      void core.showPreview(key, slotPx(slot));
    };
    // Always tells the core: a click may have opened previews (an app
    // with several windows) that this never saw; the core ignores it when
    // none show. Never sent for a click itself (see `clicked`).
    const dismiss = () => {
      cancel();
      open.current = false;
      void core.hidePreview();
    };
    return {
      enter: (app, slot) => {
        cancel();
        if (app.windows.length === 0) {
          dismiss();
        } else if (open.current) {
          show(app.key, slot);
        } else {
          timer.current = window.setTimeout(() => {
            show(app.key, slot);
          }, PREVIEW_DWELL_MS);
        }
      },
      // The core closes them soon, unless the pointer reaches them or
      // another app first; moving to another app keeps switching at once.
      leave: () => {
        cancel();
        void core.hidePreview();
      },
      dismiss,
      clicked: () => {
        cancel();
        open.current = false;
      },
    };
  }, [core]);
}
