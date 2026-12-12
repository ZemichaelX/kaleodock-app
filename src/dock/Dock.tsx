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
    cancelTiming.current = timeFirstFrame(event.timeStamp, (us) => void core.reportHoverFrame(us));
  };

  const openMenu = (event: MouseEvent | KeyboardEvent, keyboard: boolean) => {
    event.preventDefault();
    void core.openMenu(keyboard);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event, true);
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
        className="dock kd-glass"
        aria-label="Kaleo Dock"
        style={glassStyle(placement, window.devicePixelRatio, moving || hovering)}
        onContextMenu={(event) => {
          openMenu(event, false);
        }}
        onKeyDown={onKeyDown}
        // A press anywhere on the dock closes an open menu, as on the
        // taskbar; a right-click opens one instead.
        onPointerDown={(event) => {
          if (event.button !== 2) void core.dockPressed();
        }}
      >
        <span ref={glow} className="dock-glow" aria-hidden="true" />
        {probe && <span className="dock-probe" aria-hidden="true" />}
        <Apps core={core} edge={placement.edge} />
      </nav>
    </div>
  );
}
