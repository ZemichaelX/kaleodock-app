import { useEffect, useRef } from "react";
import type { DockCore } from "../ipc/core";
import { DESKTOP_TOOLTIP_KEY, TOOLTIP_DWELL_MS, slotPx } from "./usePreviewTrigger";
import { useEditing } from "./editing";
import "./ShowDesktop.css";

interface ShowDesktopProps {
  core: Pick<DockCore, "showDesktop" | "showTooltip" | "hideTooltip">;
}

/**
 * The strip at the dock's far end (Figma "Show desktop" 464:27682): a
 * click moves every window out of the way, another brings them back, as
 * Win+D does. Its button reaches to the glass's edge, so a pointer pushed
 * to the end still lands on it.
 */
export function ShowDesktop({ core }: ShowDesktopProps) {
  const timer = useRef<number | undefined>(undefined);
  const asked = useRef(false);
  const quiet = () => {
    window.clearTimeout(timer.current);
    if (!asked.current) return;
    asked.current = false;
    void core.hideTooltip();
  };
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
    },
    [],
  );
  return (
    <button
      type="button"
      className="show-desktop"
      inert={useEditing() !== null}
      aria-label="Show desktop"
      onPointerEnter={(event) => {
        const strip = event.currentTarget;
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => {
          asked.current = true;
          void core.showTooltip(DESKTOP_TOOLTIP_KEY, slotPx(strip));
        }, TOOLTIP_DWELL_MS);
      }}
      onPointerLeave={quiet}
      onPointerDown={quiet}
      onClick={() => {
        void core.showDesktop();
      }}
    />
  );
}
