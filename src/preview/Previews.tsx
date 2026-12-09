import { useEffect, useState } from "react";
import type { CSSProperties } from "react";
import type { PreviewCore, PxRect, WindowPreview } from "../ipc/core";
import { useIcons } from "../dock/useApps";
import "./Previews.css";

/** The core lays out in physical pixels; CSS pixels are those over the ratio. */
function box(rect: PxRect, ratio: number): CSSProperties {
  return { left: rect.x / ratio, top: rect.y / ratio, width: rect.width / ratio, height: rect.height / ratio };
}

/** The window previews' layout from the core, and the latest one only. */
function usePreview(core: PreviewCore): WindowPreview | null {
  const [preview, setPreview] = useState<WindowPreview | null>(null);
  useEffect(() => {
    let active = true;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .onPreview((next) => {
        heard = true;
        if (active) setPreview(next);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    void core.getPreview().then((current) => {
      if (active && !heard) setPreview(current);
    });
    return () => {
      active = false;
      stop?.();
    };
  }, [core]);
  return preview;
}

interface PreviewsProps {
  core: PreviewCore;
}

/**
 * The glass card of window previews. The core sizes the window to the card
 * and DWM draws each live thumbnail into the box left for it; this draws
 * the glass, the titles and the close buttons, and says when it has
 * painted so the window and thumbnails appear together.
 */
export function Previews({ core }: PreviewsProps) {
  const preview = usePreview(core);
  const icons = useIcons(core);

  useEffect(() => {
    if (!preview) return;
    let second = 0;
    const first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        void core.previewDrawn(preview.seq);
      });
    });
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [core, preview]);

  if (!preview) return null;
  const icon = icons.get(preview.key);
  const ratio = window.devicePixelRatio;
  return (
    <section
      className="previews"
      aria-label={`${preview.name} windows`}
      onPointerEnter={() => void core.setPreviewHovered(true)}
      onPointerLeave={() => void core.setPreviewHovered(false)}
      onKeyDown={(event) => {
        if (event.key === "Escape") void core.hidePreview();
      }}
    >
      {preview.tiles.map((tile) => {
        const title = tile.title || preview.name;
        return (
          <div key={tile.id} className="preview" style={box(tile.frame, ratio)}>
            <button
              type="button"
              className="preview-pick"
              aria-label={`Show ${title}`}
              onClick={() => void core.focusWindow(tile.id)}
            >
              <span className="preview-head">
                {icon && <img className="preview-app" src={icon} alt="" draggable={false} />}
                <span className="preview-title">{title}</span>
              </span>
            </button>
            {tile.minimized && (
              <span
                className="preview-minimized"
                style={box({ ...tile.thumb, x: tile.thumb.x - tile.frame.x, y: tile.thumb.y - tile.frame.y }, ratio)}
              >
                {icon && <img src={icon} alt="" draggable={false} />}
              </span>
            )}
            <button
              type="button"
              className="preview-close"
              aria-label={`Close ${title}`}
              onClick={(event) => {
                event.stopPropagation();
                void core.closeWindow(tile.id);
              }}
            >
              <span className="preview-close-icon" aria-hidden="true" />
            </button>
          </div>
        );
      })}
    </section>
  );
}
