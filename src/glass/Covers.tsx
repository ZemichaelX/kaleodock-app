import { useLayoutEffect, useMemo, useRef } from "react";
import type { IconBehind } from "../ipc/bindings";
import { drawNamed, NAMED } from "./named";
import "./named.css";
import { drawPanels, drawPill } from "./panel";
import { drawPatches, PANELS, PATCHES } from "./patch";
import type { Line } from "./patch";

const NONE: readonly [] = [];

const CRISP = `${PATCHES} ${PANELS}`;

/** Every layer of help. A widget can have two, and each sets a field's words again in its own to measure them. */
const HELP = `.${NAMED}, .${PATCHES}, .${PANELS}`;
const inHelp = (node: Node) => (node instanceof Element ? node : node.parentElement)?.closest(HELP) != null;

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
 * What covers the desktop icons' names behind the words of the surface it
 * stands in (named.ts), and nothing behind the others. `from` says where that
 * one rests in the window, `beside` what that depends on beside its own size.
 */
export function NamesBehind({ names, from, beside }: { names: readonly IconBehind[]; from: (surface: HTMLElement) => number; beside?: string }) {
  const drawn = useMemo(
    () => (surface: HTMLElement, layer: HTMLElement) => {
      drawNamed(surface, layer, names, from(surface));
    },
    [names, from],
  );
  return <Layer name={NAMED} drawn={drawn} beside={beside} />;
}

/** Where the words of `node` stand in `surface`, line by line. */
function standing(node: Node, surface: HTMLElement): string {
  const range = surface.ownerDocument.createRange();
  range.selectNodeContents(node);
  const { left, top } = surface.getBoundingClientRect();
  return JSON.stringify([...range.getClientRects()].map((line) => [line.left - left, line.top - top, line.width, line.height].map((at) => at.toFixed(2))));
}

/**
 * What lies between a surface's glass and all it draws. Drawn before the
 * surface is first seen with it, and again before the next frame when what it
 * shows has changed. Nothing runs while nothing changes.
 */
function Layer({ name, drawn, beside }: { name: string; drawn: (surface: HTMLElement, layer: HTMLElement) => void; beside?: string | undefined }) {
  const layer = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const own = layer.current;
    const widget = own?.parentElement;
    if (!own || !widget) return undefined;
    // Words that have changed before, as a timer's do every second, and where they stood then.
    const stood = new Map<Node, string>();
    const draw = () => {
      drawn(widget, own);
      for (const words of stood.keys()) {
        if (widget.contains(words)) stood.set(words, standing(words, widget));
        else stood.delete(words);
      }
    };
    draw();
    const changes = new MutationObserver((records) => {
      // What the other layer does in itself is no news either: they would wake each other for good (KD-608).
      const news = records.filter(({ target }) => !inHelp(target));
      if (news.length === 0) return;
      // Other words in the very same place move nothing else: only they are looked at.
      const words = new Set(news.map(({ target }) => target));
      if (news.every(({ type }) => type === "characterData") && [...words].every((one) => stood.get(one) === standing(one, widget))) return;
      for (const { type, target } of news) if (type === "characterData") stood.set(target, "");
      draw();
    });
    changes.observe(widget, { subtree: true, childList: true, characterData: true, attributeFilter: ["class", "hidden"] });
    const sizes = new ResizeObserver(draw);
    sizes.observe(widget);
    for (const child of widget.children) if (child !== own) sizes.observe(child);
    if (beside) for (const other of widget.ownerDocument.querySelectorAll(beside)) if (other !== widget) sizes.observe(other);
    // What moved or faded in is measured again where it stays.
    widget.addEventListener("transitionend", draw);
    // Words typed in a field, or scrolled along, change nothing that is watched.
    widget.addEventListener("input", draw);
    widget.addEventListener("scroll", draw, { capture: true, passive: true });
    widget.addEventListener("animationend", draw);
    // Drawn first in the font that stands in for ours: its letters are another width.
    const fonts = widget.ownerDocument.fonts as FontFaceSet | undefined;
    fonts?.addEventListener("loadingdone", draw);
    return () => {
      fonts?.removeEventListener("loadingdone", draw);
      changes.disconnect();
      sizes.disconnect();
      widget.removeEventListener("transitionend", draw);
      widget.removeEventListener("input", draw);
      widget.removeEventListener("scroll", draw, { capture: true });
      widget.removeEventListener("animationend", draw);
    };
  }, [drawn, beside]);
  return <span ref={layer} className={name} aria-hidden="true" />;
}
