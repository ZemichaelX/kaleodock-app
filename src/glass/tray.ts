import { useLayoutEffect } from "react";
import type { RefObject } from "react";

/** The core hears of a new length in steps of this, in CSS px: a clock's next minute is no news. */
const STEP = 8;

/**
 * Tells the core how far from the dock's end its tray begins (physical px),
 * now and whenever that changes: the wallpaper is judged under the tray's
 * words, and other apps' icons can make the tray twice as long.
 */
export function useTrayBegins(
  dock: RefObject<HTMLElement | null>,
  vertical: boolean,
  tell: (px: number) => Promise<void>,
) {
  useLayoutEffect(() => {
    const glass = dock.current;
    if (!glass) return;
    let told = 0;
    let tray: Element | null = null;
    const measure = () => {
      if (!tray) return;
      const whole = glass.getBoundingClientRect();
      const part = tray.getBoundingClientRect();
      const length = vertical ? whole.bottom - part.top : whole.right - part.left;
      const next = Math.ceil(Math.ceil(length / STEP) * STEP * window.devicePixelRatio);
      if (length <= 0 || next === told) return;
      told = next;
      void tell(next);
    };
    const sizes = new ResizeObserver(measure);
    sizes.observe(glass);
    // The tray comes once the core has read it.
    const find = () => {
      const now = glass.querySelector(":scope > .tray");
      if (now === tray) return;
      if (tray) sizes.unobserve(tray);
      tray = now;
      if (now) sizes.observe(now);
      measure();
    };
    find();
    const children = new MutationObserver(find);
    children.observe(glass, { childList: true });
    return () => {
      sizes.disconnect();
      children.disconnect();
    };
  }, [dock, vertical, tell]);
}
