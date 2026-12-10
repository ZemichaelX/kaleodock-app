import { useEffect, useRef, useState } from "react";
import type { FlyoutCore, FlyoutView } from "../ipc/core";
import "./Flyout.css";

/** The tooltip from the core, and the latest one only. */
function useFlyout(core: FlyoutCore): FlyoutView | null {
  const [view, setView] = useState<FlyoutView | null>(null);
  useEffect(() => {
    let active = true;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .onFlyout((next) => {
        heard = true;
        if (active) setView(next);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    void core.getFlyout().then((current) => {
      if (active && !heard) setView(current);
    });
    return () => {
      active = false;
      stop?.();
    };
  }, [core]);
  return view;
}

/** What follows the name: the window count, from 2 windows (Figma 683:69688). */
export function windowCount(windows: number): string | null {
  return windows >= 2 ? `${String(windows)} windows` : null;
}

interface FlyoutProps {
  core: FlyoutCore;
}

/**
 * The dock's tooltip (Figma "Dock tooltip" 682:56978): the app's name, and
 * its window count from 2, in a Clear glass label. Its width follows the
 * name, so once the bundled font is ready it is measured, set to whole
 * pixels and reported; the core then sizes the window to it, places it
 * beside the dock (crates/core/src/flyout.rs) and shows it.
 */
export function Flyout({ core }: FlyoutProps) {
  const view = useFlyout(core);
  const tipRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!view) return;
    let live = true;
    let first = 0;
    let second = 0;
    const measure = () => {
      const element = tipRef.current;
      if (!live || !element) return;
      element.style.width = "";
      const box = element.getBoundingClientRect();
      const width = Math.ceil(box.width);
      const height = Math.ceil(box.height);
      element.style.width = `${String(width)}px`;
      first = requestAnimationFrame(() => {
        second = requestAnimationFrame(() => {
          void core.flyoutDrawn(view.seq, width, height);
        });
      });
    };
    const element = tipRef.current;
    if (!element) return;
    // The label is measured in the font it is drawn in, never a fallback.
    void document.fonts.load(getComputedStyle(element).font, element.textContent).then(measure, measure);
    return () => {
      live = false;
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [core, view]);

  if (!view) return null;
  const count = windowCount(view.windows);
  return (
    <div
      ref={tipRef}
      className="tooltip"
      role="tooltip"
      aria-label={count ? `${view.name}, ${count}` : view.name}
      data-solid={view.solid || undefined}
    >
      <span className="tooltip-name">{view.name}</span>
      {count && <span className="tooltip-count">{count}</span>}
    </div>
  );
}
