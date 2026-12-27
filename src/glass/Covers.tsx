import { useLayoutEffect, useMemo, useRef } from "react";
import { drawCovers, LAYER } from "./cover";
import type { Place } from "./cover";
import { drawPanels, drawPill } from "./panel";
import { drawPatches, PANELS, PATCHES } from "./patch";
import type { Line } from "./patch";

const NONE: readonly [] = [];
const HERE = () => 0;

/**
 * The covers of the widget it stands in (cover.ts). With `over`, where the
 * icons' pictures and names are, only behind what one of them lies behind;
 * `from`: where the widget's left edge is among them.
 */
export function Covers({ over = NONE, from = HERE }: { over?: readonly Place[] | undefined; from?: ((widget: HTMLElement) => number) | undefined }) {
  const said = JSON.stringify(over);
  const drawn = useMemo(() => {
    const places = JSON.parse(said) as Place[];
    return (widget: HTMLElement, layer: HTMLElement) => {
      drawCovers(widget, layer, places.length > 0 ? places : undefined, from(widget));
    };
  }, [said, from]);
  return <Layer name={LAYER} drawn={drawn} />;
}

const CRISP = `${PATCHES} ${PANELS}`;

/** What `draw` puts behind a surface's texts, and nothing for the lines `alone`. */
function useDrawn(draw: (surface: HTMLElement, layer: HTMLElement, alone: readonly Line[]) => void, alone: readonly Line[]) {
  // Told again with each look: the same lines are no change.
  const lines = JSON.stringify(alone);
  return useMemo(() => {
    const known = JSON.parse(lines) as Line[];
    return (surface: HTMLElement, layer: HTMLElement) => {
      draw(surface, layer, known);
    };
  }, [draw, lines]);
}

/** The soft patches behind the texts of the surface it stands in (patch.ts): none for the lines `alone`. */
export function Patches({ alone = NONE }: { alone?: readonly Line[] | undefined }) {
  return <Layer name={PATCHES} drawn={useDrawn(drawPatches, alone)} />;
}

/** The crisp panels behind the blocks of texts of the surface it stands in (panel.ts): none for a block all `alone`. */
export function Panels({ alone = NONE }: { alone?: readonly Line[] | undefined }) {
  return <Layer name={CRISP} drawn={useDrawn(drawPanels, alone)} />;
}

/** The one crisp panel of the closed Island, or of a half of it. */
export function PillPanel() {
  return <Layer name={CRISP} drawn={drawPill} />;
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
