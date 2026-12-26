import { useEffect, useRef } from "react";
import type { PanelCore, PanelView } from "../ipc/core";
import { HELD } from "./held";

// How big a panel is, told to the core (src-tauri/src/panel.rs), which
// clips the panel's window to the card and puts the glass and the shadow
// round it. A card that changes size while it shows goes there in one step,
// its edge at the dock still (KD-416): it is held at its old size before
// anything of the new one is painted, the core makes room for both, the
// card is painted at the new size, and only then is the clip put round it.

interface Size {
  width: number;
  height: number;
}

/**
 * The longest a panel waits for its window: its page is as tall as the
 * window that was there before until WebView2 has heard of the new one.
 */
export const WINDOW_WITHIN_MS = 150;

/** The scale an element is drawn at by its own transform (1 with none). */
function drawnScale(element: HTMLElement): { x: number; y: number } {
  const transform = getComputedStyle(element).transform;
  if (!transform || transform === "none" || typeof DOMMatrixReadOnly !== "function") return { x: 1, y: 1 };
  const matrix = new DOMMatrixReadOnly(transform);
  return { x: Math.hypot(matrix.a, matrix.b) || 1, y: Math.hypot(matrix.c, matrix.d) || 1 };
}

/**
 * Its laid-out size in CSS px, a whole number of the screen's pixels: the
 * box on screen, without the short rise and scale it opens with.
 */
function sizeOf(element: HTMLElement): Size {
  const box = element.getBoundingClientRect();
  const drawn = drawnScale(element);
  const scale = window.devicePixelRatio || 1;
  const whole = (value: number) => Math.round(value * scale) / scale;
  return { width: whole(box.width / drawn.x), height: whole(box.height / drawn.y) };
}

/** What a panel's size needs to know of it. */
type Sized = Pick<PanelView, "seq" | "frame">;

/**
 * Tells the core `panel`'s size once its own content is drawn (`ready`), a
 * frame after layout, when what was measured is what is painted; and again
 * whenever it changes. Give the ref to the panel's card.
 */
export function useReportSize(core: Pick<PanelCore, "panelDrawn">, panel: Sized | null, ready: boolean) {
  const root = useRef<HTMLElement>(null);
  const seq = panel?.seq;
  const tall = panel?.frame?.height;
  useEffect(() => {
    const element = root.current;
    if (seq === undefined || !ready || !element) return;
    /** What the core was last told. */
    let told: Size | null = null;
    let frame = 0;
    let settling = 0;
    let held = false;
    let gone = false;
    let waited = false;

    /** The page has the window this panel is drawn in, not the last one's. */
    const inWindow = () =>
      waited || tall === undefined || window.innerHeight + 1 >= tall / (window.devicePixelRatio || 1);

    const tell = () => {
      const size = sizeOf(element);
      if (held || size.height === 0 || (size.width === told?.width && size.height === told.height)) return;
      told = size;
      void core.panelDrawn(seq, size.width, size.height, false);
    };
    const report = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => {
          // Else `resize` asks again.
          if (inWindow()) tell();
        });
      });
    };

    const hold = (height: number) => {
      held = true;
      element.style.height = `${String(height)}px`;
      element.setAttribute(HELD, "");
    };
    const letGo = () => {
      held = false;
      element.style.height = "";
      element.removeAttribute(HELD);
    };
    /** The new size is on screen: the clip, the glass and the shadow fit it. */
    const settle = ({ width, height }: Size) => {
      settling = requestAnimationFrame(() => {
        settling = requestAnimationFrame(() => {
          void core.panelDrawn(seq, width, height, false);
        });
      });
    };
    /** Asks for room for `to`, with the card held at the height on screen. */
    const step = (from: number, to: Size) => {
      cancelAnimationFrame(settling);
      told = to;
      hold(from);
      const go = () => {
        if (gone) return;
        letGo();
        const now = sizeOf(element);
        // It changed once more meanwhile: room for that first.
        if (now.height !== 0 && now.height !== to.height) step(from, now);
        else settle(to);
      };
      core.panelDrawn(seq, to.width, to.height, true).then(go, go);
    };

    /** Before the new size is painted. */
    const change = () => {
      if (held) return;
      // The core shows the panel with the first size it is told.
      if (!told) {
        report();
        return;
      }
      const to = sizeOf(element);
      if (to.height === 0) return;
      if (to.height === told.height) tell();
      else step(told.height, to);
    };

    const observer = new ResizeObserver(change);
    observer.observe(element);
    window.addEventListener("resize", report);
    const timer = setTimeout(() => {
      waited = true;
      if (!told) report();
    }, WINDOW_WITHIN_MS);
    // Measured in the font it is drawn in, never a fallback.
    void document.fonts.ready.then(change);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", report);
      clearTimeout(timer);
      cancelAnimationFrame(frame);
      cancelAnimationFrame(settling);
      gone = true;
      letGo();
    };
  }, [core, seq, tall, ready]);
  return root;
}
