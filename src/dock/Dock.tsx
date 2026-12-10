import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent } from "react";
import type { DockCore } from "../ipc/core";
import { Apps } from "./Apps";
import { timeFirstFrame } from "./firstFrame";
import { glassStyle } from "./glassLayout";
import { useGlassMove } from "./useGlassMove";
import { useFirstPaint } from "./useFirstPaint";
import { usePlacement } from "./usePlacement";
import { usePulse } from "./usePulse";
import "./Dock.css";

interface DockProps {
  core: DockCore;
  /** Measurement build only: a slot that magnifies on hover, to time it. */
  probe?: boolean;
}

/** The dock bar: the glass and the apps on it. */
export function Dock({ core, probe = false }: DockProps) {
  const placement = usePlacement(core);
  useFirstPaint(core.ready);
  const glass = useRef<HTMLElement>(null);
  const moving = useGlassMove(placement, glass, core.settled);
  const band = useRef<HTMLDivElement>(null);
  const glow = useRef<HTMLSpanElement>(null);
  usePulse(core, band, glow);
  const [hovering, setHovering] = useState(false);
  const cancelTiming = useRef<(() => void) | undefined>(undefined);
  useEffect(() => () => cancelTiming.current?.(), []);

  // Memory goes back to Normal the moment the pointer arrives; the core logs
  // how long this hover took to reach its first frame.
  const onPointerEnter = (event: PointerEvent) => {
    setHovering(true);
    void core.setActive(true);
    cancelTiming.current?.();
    cancelTiming.current = timeFirstFrame(
      event.timeStamp,
      (us) => void core.reportHoverFrame(us),
    );
  };

  const openMenu = (event: MouseEvent | KeyboardEvent) => {
    event.preventDefault();
    void core.openMenu();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey))
      openMenu(event);
  };

  return (
    <div
      ref={band}
      className="dock-band"
      data-edge={placement.edge}
      data-size={placement.size}
      onPointerEnter={onPointerEnter}
      onPointerLeave={() => {
        setHovering(false);
        void core.setActive(false);
      }}
    >
      <nav
        ref={glass}
        className="dock"
        aria-label="Kaleo Dock"
        style={glassStyle(
          placement,
          window.devicePixelRatio,
          moving || hovering,
        )}
        onContextMenu={openMenu}
        onKeyDown={onKeyDown}
      >
        <span ref={glow} className="dock-glow" aria-hidden="true" />
        {probe && <span className="dock-probe" aria-hidden="true" />}
        <Apps core={core} edge={placement.edge} />
      </nav>
    </div>
  );
}
