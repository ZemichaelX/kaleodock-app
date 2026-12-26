import { useLayoutEffect, useRef } from "react";
import { drawCovers, LAYER } from "./cover";

/**
 * The covers of the widget it stands in (cover.ts). Drawn before the widget
 * is first seen with them, and again before the next frame when what it shows
 * has changed. Nothing runs while nothing changes.
 */
export function Covers() {
  const layer = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const own = layer.current;
    const widget = own?.parentElement;
    if (!own || !widget) return undefined;
    const draw = () => {
      drawCovers(widget, own);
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
    widget.addEventListener("animationend", draw);
    // A text drawn before Kaleo's own font was there is narrower with it.
    const { fonts } = document as { fonts?: FontFaceSet };
    fonts?.addEventListener("loadingdone", draw);
    return () => {
      fonts?.removeEventListener("loadingdone", draw);
      changes.disconnect();
      sizes.disconnect();
      widget.removeEventListener("transitionend", draw);
      widget.removeEventListener("animationend", draw);
    };
  }, []);
  return <span ref={layer} className={LAYER} aria-hidden="true" />;
}
