import type { PxRect } from "../ipc/core";
import { currentLayout, layoutLabel, useLanguage } from "./languageCore";
import type { LanguageCore } from "./languageCore";
import "./languageTile.css";

function anchorOf(element: Element): PxRect {
  const rect = element.getBoundingClientRect();
  const scale = window.devicePixelRatio;
  return {
    x: Math.round(rect.left * scale),
    y: Math.round(rect.top * scale),
    width: Math.round(rect.width * scale),
    height: Math.round(rect.height * scale),
  };
}

interface LanguageTileProps {
  core: LanguageCore;
  /** Its list is on screen: the tile shows Panel = Open. */
  open: boolean;
  /** Opens the list above the tile, or closes it if it is open. */
  onOpen: (anchor: PxRect, keyboard: boolean) => Promise<void>;
}

/**
 * The input language (Figma "Tray language" 462:27428): "ENG" over "US",
 * after other apps' icons. It is there only with more than one keyboard
 * layout installed. A click opens the list of layouts; Windows' own
 * Win + Space still switches, and the tile follows it. The hidden taskbar
 * was the only place Windows showed this.
 */
export function LanguageTile({ core, open, onOpen }: LanguageTileProps) {
  const view = useLanguage(core);
  const layout = currentLayout(view);
  if (!layout) return null;
  return (
    <button
      type="button"
      className="tile tile-language"
      data-panel={open ? "open" : undefined}
      data-opener="language"
      aria-expanded={open}
      aria-label={`Keyboard: ${layoutLabel(layout)}`}
      onClick={(event) => {
        void onOpen(anchorOf(event.currentTarget), event.detail === 0);
      }}
    >
      <span className="language-short">{layout.short}</span>
      {layout.region ? <span className="language-region">{layout.region}</span> : null}
    </button>
  );
}
