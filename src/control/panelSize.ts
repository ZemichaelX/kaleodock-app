import { useEffect, useLayoutEffect, useRef } from "react";
import type { GlassLook, PanelCore, PanelView } from "../ipc/core";
import { GLIDING } from "./gliding";

// How big a panel is, told to the core (src-tauri/src/panel.rs), which
// clips the panel's window to the card and puts the glass and the shadow
// round it. A card that changes size while it shows glides there from its
// edge at the dock (KD-416): it is held at its old size before anything of
// the new one is painted, the core makes room for the whole way, and only
// then does it move.

interface Size {
  width: number;
  height: number;
}

/**
 * The longest a panel waits for its window: its page is as tall as the
 * window that was there before until WebView2 has heard of the new one.
 */
export const WINDOW_WITHIN_MS = 150;

/** The glide's curve, the same as the core's (kaleo_core::flyout::glide). */
const EASE = "cubic-bezier(0.2, 0.8, 0.2, 1)";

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

/**
 * How long a change of size takes, from the card's styles. With animations
 * off in Windows that is 1 ms: the card is still held until the core has
 * made room, then it is there. 0 where nothing can be animated.
 */
function glideMs(element: HTMLElement): number {
  if (typeof element.animate !== "function") return 0;
  const ms = parseFloat(getComputedStyle(element).getPropertyValue("--panel-glide"));
  return Number.isFinite(ms) ? Math.max(1, Math.round(ms)) : 1;
}

/** What a panel's size needs to know of it. */
type Sized = Pick<PanelView, "seq" | "frame" | "look">;

/**
 * Tells the core `panel`'s size once its own content is drawn (`ready`), a
 * frame after layout, when what was measured is what is painted; and again
 * whenever it changes. The look it is drawn in goes with it: the core reads
 * what is behind the panel meanwhile, and one that takes another look than
 * it was first given shows only once it is drawn in that (KD-428). Give the
 * ref to the panel's card.
 */
export function useReportSize(core: Pick<PanelCore, "panelDrawn">, panel: Sized | null, ready: boolean) {
  const root = useRef<HTMLElement>(null);
  const seq = panel?.seq;
  const tall = panel?.frame?.height;
  const dark = panel?.look.dark;
  const guard = panel?.look.guard;
  const help = panel?.look.help;
  const drawnIn = useRef<GlassLook>({ dark: false, guard: 0 });
  const relooked = useRef<(() => void) | null>(null);
  useLayoutEffect(() => {
    if (dark === undefined || guard === undefined) return;
    // The whole look it was given, help too: the core shows the panel only
    // once it is drawn in its own look.
    drawnIn.current = help === undefined ? { dark, guard } : { dark, guard, help };
    relooked.current?.();
  }, [dark, guard, help]);
  useEffect(() => {
    const element = root.current;
    if (seq === undefined || !ready || !element) return;
    /** What the core was last told. */
    let told: Size | null = null;
    let toldIn: GlassLook | null = null;
    let frame = 0;
    let glide: Animation | null = null;
    let waited = false;

    /** The page has the window this panel is drawn in, not the last one's. */
    const inWindow = () =>
      waited || tall === undefined || window.innerHeight + 1 >= tall / (window.devicePixelRatio || 1);

    const tell = () => {
      const size = sizeOf(element);
      const look = drawnIn.current;
      const sameLook = look.dark === toldIn?.dark && look.guard === toldIn.guard && look.help === toldIn.help;
      if (glide || size.height === 0) return;
      if (sameLook && size.width === told?.width && size.height === told.height) return;
      told = size;
      toldIn = look;
      void core.panelDrawn(seq, size.width, size.height, 0, look);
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

    /** Before the new size is painted: held at the old one, then moved. */
    const change = () => {
      if (glide) return;
      // The core shows the panel with the first size it is told.
      if (!told) {
        report();
        return;
      }
      const ms = glideMs(element);
      const [from, to] = [told, sizeOf(element)];
      if (to.height === 0 || (to.height === from.height && to.width === from.width)) return;
      if (ms === 0 || to.height === from.height) {
        tell();
        return;
      }
      told = to;
      element.setAttribute(GLIDING, "");
      const px = (value: number) => ({ height: `${String(value)}px` });
      const moving = element.animate([px(from.height), px(to.height)], { duration: ms, easing: EASE, fill: "both" });
      moving.pause();
      glide = moving;
      const go = () => {
        if (glide === moving) moving.play();
      };
      core.panelDrawn(seq, to.width, to.height, ms, drawnIn.current).then(go, go);
      moving.onfinish = () => {
        if (glide !== moving) return;
        glide = null;
        moving.cancel();
        element.removeAttribute(GLIDING);
        // What came meanwhile.
        change();
      };
    };

    // The core only waits for the new look to be the page's own: measuring
    // the card settles its styles, and nothing of it is on screen yet.
    relooked.current = () => {
      if (told) tell();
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
      relooked.current = null;
      observer.disconnect();
      window.removeEventListener("resize", report);
      clearTimeout(timer);
      cancelAnimationFrame(frame);
      glide?.cancel();
      glide = null;
      element.removeAttribute(GLIDING);
    };
  }, [core, seq, tall, ready]);
  return root;
}
