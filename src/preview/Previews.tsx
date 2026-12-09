import { useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, WheelEvent } from "react";
import type {
  PreviewCore,
  PreviewTile,
  PxRect,
  WindowPreview,
} from "../ipc/core";
import { useIcons } from "../dock/useApps";
import "./Previews.css";

/** The core lays out in physical pixels; CSS pixels are those over the ratio. */
function box(rect: PxRect, ratio: number): CSSProperties {
  return {
    left: rect.x / ratio,
    top: rect.y / ratio,
    width: rect.width / ratio,
    height: rect.height / ratio,
  };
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

/** Wheel steps closer together than this move one tile, not several. */
const WHEEL_STEP_MS = 120;

/** Tiles run along x (a dock at the top or bottom) or along y. */
function alongX(tiles: PreviewTile[]): boolean {
  const [first, second] = tiles;
  return first?.frame.x !== second?.frame.x || !second;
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

  const lastWheel = useRef(0);

  if (!preview) return null;
  const icon = icons.get(preview.key);
  const ratio = window.devicePixelRatio;
  const { first, visible } = preview;
  const more = {
    before: first > 0,
    after: first + visible < preview.tiles.length,
  };
  const scrollTo = (next: number) => {
    const last = preview.tiles.length - visible;
    const to = Math.min(Math.max(next, 0), last);
    if (to !== first) void core.scrollPreview(to);
  };
  const onWheel = (event: WheelEvent) => {
    if (!more.before && !more.after) return;
    const delta =
      Math.abs(event.deltaY) >= Math.abs(event.deltaX)
        ? event.deltaY
        : event.deltaX;
    if (delta === 0 || event.timeStamp - lastWheel.current < WHEEL_STEP_MS)
      return;
    lastWheel.current = event.timeStamp;
    scrollTo(first + Math.sign(delta));
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") void core.hidePreview();
    else if (event.key === "ArrowRight" || event.key === "ArrowDown")
      scrollTo(first + 1);
    else if (event.key === "ArrowLeft" || event.key === "ArrowUp")
      scrollTo(first - 1);
  };
  return (
    <section
      className="previews"
      aria-label={`${preview.name} windows`}
      data-axis={alongX(preview.tiles) ? "x" : "y"}
      data-more-before={more.before || undefined}
      data-more-after={more.after || undefined}
      data-solid={preview.solid || undefined}
      onPointerEnter={() => void core.setPreviewHovered(true)}
      onPointerLeave={() => void core.setPreviewHovered(false)}
      onWheel={onWheel}
      onKeyDown={onKeyDown}
    >
      <div className="preview-strip">
        {preview.tiles.map((tile, at) => {
          const title = tile.title || preview.name;
          if (!tile.shown) {
            // Scrolled off, or a sliver at a side: a click brings it in.
            return (
              <div
                key={tile.id}
                className="preview"
                data-off
                style={box(tile.frame, ratio)}
                aria-hidden="true"
              >
                <button
                  type="button"
                  className="preview-pick"
                  tabIndex={-1}
                  onClick={() => {
                    scrollTo(at < first ? at : at - visible + 1);
                  }}
                >
                  <span className="preview-head">
                    {icon && (
                      <img
                        className="preview-app"
                        src={icon}
                        alt=""
                        draggable={false}
                      />
                    )}
                    <span className="preview-title">{title}</span>
                  </span>
                </button>
                <span
                  className="preview-minimized"
                  style={box(
                    {
                      ...tile.thumb,
                      x: tile.thumb.x - tile.frame.x,
                      y: tile.thumb.y - tile.frame.y,
                    },
                    ratio,
                  )}
                >
                  {icon && <img src={icon} alt="" draggable={false} />}
                </span>
              </div>
            );
          }
          return (
            <div
              key={tile.id}
              className="preview"
              style={box(tile.frame, ratio)}
            >
              <button
                type="button"
                className="preview-pick"
                aria-label={`Show ${title}`}
                onClick={() => void core.focusWindow(tile.id)}
              >
                <span className="preview-head">
                  {icon && (
                    <img
                      className="preview-app"
                      src={icon}
                      alt=""
                      draggable={false}
                    />
                  )}
                  <span className="preview-title">{title}</span>
                </span>
              </button>
              {tile.minimized && (
                <span
                  className="preview-minimized"
                  style={box(
                    {
                      ...tile.thumb,
                      x: tile.thumb.x - tile.frame.x,
                      y: tile.thumb.y - tile.frame.y,
                    },
                    ratio,
                  )}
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
      </div>
    </section>
  );
}
