import { useLayoutEffect, useMemo, useRef } from "react";
import { drawCovers, LAYER } from "./cover";
import { drawPatches, PATCHES } from "./patch";
import type { Line } from "./patch";

/** The covers of the widget it stands in (cover.ts). */
export function Covers() {
  return <Layer name={LAYER} drawn={drawCovers} />;
}

const NONE: readonly Line[] = [];

/** The soft patches behind the texts of the surface it stands in (patch.ts): none for the lines `alone`. */
export function Patches({ alone = NONE }: { alone?: readonly Line[] | undefined }) {
  // Told again with each look: the same lines are no change.
  const lines = JSON.stringify(alone);
  const drawn = useMemo(() => {
    const known = JSON.parse(lines) as Line[];
    return (surface: HTMLElement, layer: HTMLElement) => {
      drawPatches(surface, layer, known);
    };
  }, [lines]);
  return <Layer name={PATCHES} drawn={drawn} />;
}

/**
 * What lies between a surface's glass and all it draws. Drawn before the
 * surface is first seen with it, and again before the next frame when what it
 * shows has changed. Nothing runs while nothing changes.
 */
function Layer({ name, drawn }: { name: string; drawn: (surface: HTMLElement, layer: HTMLElement) => void }) {
  const layer = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const own = layer.current;
    const widget = own?.parentElement;
    if (!own || !widget) return undefined;
    const draw = () => {
      drawn(widget, own);
    };
    draw();
    const changes = new MutationObserver((records) => {
      if (records.some(({ target }) => !own.contains(target))) draw();
    });
    changes.observe(widget, { subtree: true, childList: true, characterData: true, attributeFilter: ["class", "hidden"] });
    const sizes = new ResizeObserver(draw);
    sizes.observe(widget);
    for (const child of widget.children) if (child !== own) sizes.observe(child);
    // What moved or faded in is measured again where it stays.
    widget.addEventListener("transitionend", draw);
    // Words typed in a field, or scrolled along, change nothing that is watched.
    widget.addEventListener("input", draw);
    widget.addEventListener("scroll", draw, { capture: true, passive: true });
    widget.addEventListener("animationend", draw);
    return () => {
      changes.disconnect();
      sizes.disconnect();
      widget.removeEventListener("transitionend", draw);
      widget.removeEventListener("input", draw);
      widget.removeEventListener("scroll", draw, { capture: true });
      widget.removeEventListener("animationend", draw);
    };
  }, [drawn]);
  return <span ref={layer} className={name} aria-hidden="true" />;
}
