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
/** How long it rests before the app's name shows, as on the Windows 11 taskbar. */
export const TOOLTIP_DWELL_MS = 400;
/** The key the core shows the Start button's tooltip for ("Start"). */
export const START_TOOLTIP_KEY = "start";
/** The key the Search button's tooltip is asked for by: the core says "Search". */
export const SEARCH_TOOLTIP_KEY = "search";
/** The key the "More apps" button's tooltip is asked for by. */
export const MORE_TOOLTIP_KEY = "moreApps";
/** The Show desktop strip's: the core says "Show desktop". */
export const DESKTOP_TOOLTIP_KEY = "showDesktop";

export interface PreviewTrigger {
  /** The pointer arrived on an app's slot. */
  enter: (app: DockAppInfo, slot: Element) => void;
  /** The pointer arrived on the Start button: its tooltip after a rest. */
  enterStart: (slot: Element) => void;
  /** The pointer arrived on the Search button: its tooltip after a rest. */
  enterSearch: (slot: Element) => void;
  /** The pointer arrived on "More apps": its tooltip after a rest. */
  enterMore: (slot: Element) => void;
  /**
   * Whether an icon that slid under the still pointer may tell of itself:
   * not after a press or whatever it opened, until the pointer arrives
   * somewhere by itself.
   */
  slides: () => boolean;
  /** The pointer left `slot` (the core waits a moment before closing previews). */
  leave: (slot: Element) => void;
  /** The pointer left the apps: no previews or tooltip now. */
  away: () => void;
  /** A menu or a drag: the same. */
  dismiss: () => void;
  /** A press on the dock: the tooltip goes. Previews are the click's to decide. */
  pressed: () => void;
  /**
   * A click on an app: no hover previews from this rest. The core closes
   * or toggles any that show once it has decided the click, so nothing is
   * sent here that could arrive after that decision. A running app's name
   * and window count show if the pointer stays.
   */
  clicked: (app: DockAppInfo, slot: Element) => void;
}

/**
 * What resting the pointer on an app shows (`docs/dock-behaviour.md`):
 * a running app's window previews, else its name (the tooltip). Once
 * previews are open, moving to another running app switches at once. The
 * tooltip goes as soon as the pointer leaves or presses; the core never
 * shows it while a menu or previews are open.
 *
 * One timer serves both rests, so arriving on a slot costs what it did
 * before there was a tooltip: one timer set, and no message to the core
 * unless one was asked for. Nothing about the tooltip runs until the rest
 * is over.
 */
export function usePreviewTrigger(core: DockCore): PreviewTrigger {
  const timer = useRef<number | undefined>(undefined);
  const open = useRef(false);
  const tipAsked = useRef(false);
  /** The slot the pointer is on. */
  const over = useRef<Element | null>(null);
  /** A press or a menu came since the pointer arrived there. */
  const used = useRef(false);
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
    },
    [],
  );
  return useMemo(() => {
    const rest = (ms: number, then: () => void) => {
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => {
        timer.current = undefined;
        then();
      }, ms);
    };
    // Whether the pointer has only now come to `slot`: magnify may have told
    // of it before the browser does (KD-519).
    const arrives = (slot: Element) => {
      const news = over.current !== slot;
      over.current = slot;
      used.current = false;
      return news;
    };
    const cancel = () => {
      window.clearTimeout(timer.current);
      timer.current = undefined;
    };
    const show = (key: string, slot: Element) => {
      open.current = true;
      void core.showPreview(key, slotPx(slot));
    };
    const tipLater = (key: string, slot: Element) => {
      rest(TOOLTIP_DWELL_MS, () => {
        tipAsked.current = true;
        void core.showTooltip(key, slotPx(slot));
      });
    };
    // Only sent when a tooltip was asked for: most pointer moves have none.
    const hideTip = () => {
      if (!tipAsked.current) return;
      tipAsked.current = false;
      void core.hideTooltip();
    };
    // Always tells the core: a click may have opened previews (an app
    // with several windows) that this never saw; the core ignores it when
    // none show. Never sent for a click itself (see `clicked`).
    const dismiss = () => {
      over.current = null;
      used.current = true;
      cancel();
      hideTip();
      open.current = false;
      void core.hidePreview();
    };
    return {
      enter: (app, slot) => {
        if (!arrives(slot)) return;
        cancel();
        hideTip();
        if (app.windows.length === 0) {
          open.current = false;
          void core.hidePreview();
          tipLater(app.key, slot);
        } else if (open.current) {
          show(app.key, slot);
        } else {
          rest(PREVIEW_DWELL_MS, () => {
            show(app.key, slot);
          });
        }
      },
      enterStart: (slot) => {
        if (!arrives(slot)) return;
        cancel();
        hideTip();
        void core.hidePreview();
        tipLater(START_TOOLTIP_KEY, slot);
      },
      enterSearch: (slot) => {
        if (!arrives(slot)) return;
        cancel();
        hideTip();
        void core.hidePreview();
        tipLater(SEARCH_TOOLTIP_KEY, slot);
      },
      enterMore: (slot) => {
        if (!arrives(slot)) return;
        cancel();
        hideTip();
        void core.hidePreview();
        tipLater(MORE_TOOLTIP_KEY, slot);
      },
      // The core closes them soon, unless the pointer reaches them or
      // another app first; moving to another app keeps switching at once.
      leave: (slot) => {
        // Of one that slid away from under the pointer: it is on the next.
        if (over.current !== slot) return;
        over.current = null;
        cancel();
        hideTip();
        void core.hidePreview();
      },
      slides: () => !used.current,
      away: () => {
        dismiss();
        used.current = false;
      },
      dismiss,
      pressed: () => {
        used.current = true;
        cancel();
        hideTip();
      },
      clicked: (app, slot) => {
        used.current = true;
        cancel();
        hideTip();
        open.current = false;
        if (app.windows.length > 0) tipLater(app.key, slot);
      },
    };
  }, [core]);
}
