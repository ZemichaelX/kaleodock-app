import { useEffect, useRef, useState } from "react";
import { lookAttributes } from "../design/look";
import type { FlyoutCore, FlyoutView } from "../ipc/core";
import { InUse } from "../privacy/InUse";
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

/** What follows an app dragged off the dock (Figma 682:56984). */
export const CANCEL_LABEL = "Let go to cancel";

interface FlyoutProps {
  core: FlyoutCore;
}

/**
 * What the dock shows beside or above it without taking focus: the
 * tooltip (Figma "Dock tooltip" 682:56978), the app's name and its window
 * count from 2 in a Clear glass label; or an app dragged off the dock
 * (Figma "Lifted outside" 682:56984), its tile faded to 55% with "Let go
 * to cancel" under it. Their width follows the text, so once the bundled
 * font is ready they are measured, set to whole pixels and reported; the
 * core then sizes the window to them, places it (crates/core/src/flyout.rs)
 * and shows it.
 */
export function Flyout({ core }: FlyoutProps) {
  const view = useFlyout(core);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!view) return;
    let live = true;
    let first = 0;
    let second = 0;
    const measure = () => {
      const element = rootRef.current;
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
    const element = rootRef.current;
    if (!element) return;
    // Measured in the font it is drawn in, never a fallback.
    void document.fonts.load(getComputedStyle(element).font, element.textContent).then(measure, measure);
    return () => {
      live = false;
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [core, view]);

  if (!view) return null;
  const { content } = view;
  if (content.kind === "ghost") {
    return (
      <div
        ref={rootRef}
        className="flyout flyout-ghost"
        {...lookAttributes(view.look)}
      >
        <div className="ghost-tile kd-glass" aria-hidden="true">
          {content.icon ? (
            <img className="ghost-icon" src={content.icon} alt="" draggable={false} />
          ) : (
            <span className="ghost-icon ghost-icon-blank">{content.name.slice(0, 1)}</span>
          )}
        </div>
        <div className="tooltip kd-glass kd-glass-drop" role="tooltip" aria-label={`${content.name}: ${CANCEL_LABEL}`}>
          <span className="tooltip-name">{CANCEL_LABEL}</span>
        </div>
      </div>
    );
  }
  if (content.kind === "inUse") {
    return (
      <div ref={rootRef} className="flyout" {...lookAttributes(view.look)}>
        <InUse rows={content.rows} />
      </div>
    );
  }
  if (content.kind === "note") {
    return (
      <div ref={rootRef} className="flyout" {...lookAttributes(view.look)}>
        <div className="tooltip tooltip-note kd-glass" role="tooltip" aria-label={`${content.title}, ${content.detail}`}>
          <span className="tooltip-name">{content.title}</span>
          <span className="tooltip-detail">{content.detail}</span>
        </div>
      </div>
    );
  }
  const count = windowCount(content.windows);
  return (
    <div ref={rootRef} className="flyout" {...lookAttributes(view.look)}>
      <div className="tooltip kd-glass" role="tooltip" aria-label={count ? `${content.name}, ${count}` : content.name}>
        <span className="tooltip-name">{content.name}</span>
        {count && <span className="tooltip-count">{count}</span>}
      </div>
    </div>
  );
}
