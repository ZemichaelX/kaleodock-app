import { useEffect, useRef } from "react";
import type { PointerEvent } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import type { PxRect } from "../ipc/core";
import { TOOLTIP_DWELL_MS } from "../dock/usePreviewTrigger";
import { inUseLabel, usePrivacy } from "./privacyCore";
import type { PrivacyCore, Sensor } from "./privacyCore";
import "./privacy.css";

const ICON: Record<Sensor, IconName> = {
  camera: "camera",
  microphone: "microphone",
  location: "map-pin",
};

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

interface PrivacyTileProps {
  core: PrivacyCore;
  /** Takes the flyout away (the tray's own tooltip call). */
  hideTooltip: () => Promise<void>;
}

/**
 * The "in use" dots (Figma "Tray privacy" 462:27378), first in the tray:
 * a dot and its icon for the camera, the microphone and location while
 * any app uses it, and for 3 s after. The tile is there only then. The
 * hidden taskbar was the only place Windows showed this.
 *
 * Resting on it lists which app uses what ("Privacy flyout" 462:27415); a
 * click opens Windows' own privacy settings.
 */
export function PrivacyTile({ core, hideTooltip }: PrivacyTileProps) {
  const view = usePrivacy(core);
  const timer = useRef(0);
  const shown = useRef(false);
  const hide = () => {
    window.clearTimeout(timer.current);
    if (shown.current) {
      shown.current = false;
      void hideTooltip();
    }
  };
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
      if (shown.current) void hideTooltip();
    },
    [hideTooltip],
  );
  const some = view.rows.length > 0;
  useEffect(() => {
    // The last dot went while the flyout was up: it goes with the tile.
    if (!some && shown.current) {
      shown.current = false;
      void hideTooltip();
    }
  }, [some, hideTooltip]);
  if (!some) return null;
  const rest = (event: PointerEvent<HTMLElement>) => {
    const element = event.currentTarget;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      shown.current = true;
      void core.showFlyout(anchorOf(element));
    }, TOOLTIP_DWELL_MS);
  };
  return (
    <button
      type="button"
      className="tile tile-privacy"
      aria-label={`${inUseLabel(view.rows)} Opens privacy settings`}
      onPointerEnter={rest}
      onPointerLeave={hide}
      onPointerDownCapture={hide}
      onClick={() => {
        void core.openSettings();
      }}
    >
      {view.rows.map((row) => (
        <span key={row.sensor} className="privacy-pair" data-sensor={row.sensor}>
          <span className="privacy-dot" />
          <Icon name={ICON[row.sensor]} size={20} />
        </span>
      ))}
    </button>
  );
}
