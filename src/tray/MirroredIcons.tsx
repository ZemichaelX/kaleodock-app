import { useEffect, useRef } from "react";
import type { PointerEvent } from "react";
import type { MirroredIcon, PxRect, TrayCore } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { TOOLTIP_DWELL_MS } from "../dock/usePreviewTrigger";

/** A tooltip's lines as one line, for Narrator: "Steam, Online". */
export function iconLabel(name: string): string {
  return name
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line !== "")
    .join(", ");
}

/** The icon's rectangle in the dock window, in physical pixels. */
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

function Icon({ icon, core }: { icon: MirroredIcon; core: TrayCore }) {
  const timer = useRef(0);
  const shown = useRef(false);
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
      if (shown.current) void core.hideTooltip();
    },
    [core],
  );
  const hide = () => {
    window.clearTimeout(timer.current);
    if (shown.current) {
      shown.current = false;
      void core.hideTooltip();
    }
  };
  const rest = (event: PointerEvent<HTMLElement>) => {
    const element = event.currentTarget;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      shown.current = true;
      void core.showIconTooltip(icon.id, anchorOf(element));
    }, TOOLTIP_DWELL_MS);
  };
  // The app's own menu, never the dock's as well.
  const openMenu = (event: { preventDefault(): void; stopPropagation(): void }) => {
    event.preventDefault();
    event.stopPropagation();
    hide();
    void core.clickTrayIcon(icon.id, true);
  };
  const label = iconLabel(icon.name);
  return (
    <button
      type="button"
      className="mirror"
      aria-label={label || "App icon"}
      onPointerEnter={rest}
      onPointerLeave={hide}
      onPointerDownCapture={hide}
      onClick={() => {
        void core.clickTrayIcon(icon.id, false);
      }}
      onContextMenu={openMenu}
      onKeyDown={(event) => {
        if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event);
      }}
    >
      {icon.picture ? (
        <img className="mirror-picture" src={icon.picture} alt="" draggable={false} />
      ) : (
        <span className="mirror-picture mirror-blank" aria-hidden="true">
          {label.slice(0, 1)}
        </span>
      )}
    </button>
  );
}

/**
 * Other apps' icons from Windows' notification area (Steam, OneDrive,
 * Discord), mirrored before the tray tiles as bare icons (Figma 833:39939).
 * A click goes to the app as a click on its icon; the right button opens
 * the app's own menu. The pictures are still: Windows doesn't share live
 * ones. Only icons turned on in Windows' Settings > Taskbar > Other system
 * tray icons are here.
 */
export function MirroredIcons({ core }: { core: TrayCore }) {
  const icons = useCoreValue(core.getTrayIcons, core.onTrayIcons);
  if (!icons || icons.length === 0) return null;
  return (
    <div className="mirrors" role="group" aria-label="Other apps' icons">
      {icons.map((icon) => (
        <Icon key={icon.id} icon={icon} core={core} />
      ))}
    </div>
  );
}
