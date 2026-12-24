import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent } from "react";
import { dockFrostAt } from "../glass/place";
import { useTrayBegins } from "../glass/tray";
import type { DockCore, DockWidgetsCore, TrayCore } from "../ipc/core";
import { Tray } from "../tray/Tray";
import { Apps } from "./Apps";
import { DockWidgets } from "./DockWidgets";
import { ShowDesktop } from "./ShowDesktop";
import { timeFirstFrame } from "./firstFrame";
import { atScreenEdge, glassStyle, hiddenStyle, onSide } from "./glassLayout";
import { openerOf } from "./opener";
import { useAutoHide } from "./useAutoHide";
import { useGlassMove } from "./useGlassMove";
import { useDrawnOnScreen } from "./useDrawnOnScreen";
import { usePlacement } from "./usePlacement";
import { usePulse } from "./usePulse";
import { useRaised } from "./useRaised";
import { useReducedMotion } from "./useReducedMotion";
import { useViewport } from "./useViewport";
import "./Dock.css";

interface DockProps {
  core: DockCore;
  /** The tray tiles at the dock's end; left out, the dock shows only apps. */
  tray?: TrayCore;
  /** The widgets pinned to the dock, between the apps and the tray. */
  widgets?: DockWidgetsCore;
  /** Measurement build only: a slot that magnifies on hover, to time it. */
  probe?: boolean;
}

/** The dock bar: the glass, the apps on it, pinned widgets and the tray tiles at its end. */
export function Dock({ core, tray, widgets, probe = false }: DockProps) {
  const placement = usePlacement(core);
  useDrawnOnScreen(core.ready);
  const glass = useRef<HTMLElement>(null);
  const moving = useGlassMove(placement, glass, core.settled);
  useTrayBegins(glass, placement.edge === "left" || placement.edge === "right", core.reportTray);
  const reduced = useReducedMotion();
  useAutoHide(placement, glass, core.slid, reduced);
  const band = useRef<HTMLDivElement>(null);
  const glow = useRef<HTMLSpanElement>(null);
  usePulse(core, band, glow);
  const onRaised = useRaised(core, glass);
  const page = useViewport();
  const [hovering, setHovering] = useState(false);
  const [widgetsBehind, setWidgetsBehind] = useState<readonly number[]>([]);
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
    // Esc in the tray (Win+B put the keyboard there) gives it back, as Esc
    // in the apps does.
    else if (event.key === "Escape" && event.target instanceof HTMLElement && event.target.closest(".tray")) {
      event.target.blur();
      void core.returnKeyboard();
    }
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
        id="dock-glass"
        className="dock kd-glass"
        aria-label="Kaleo Dock"
        style={{
          ...glassStyle(placement, window.devicePixelRatio, moving || hovering, page),
          ...dockFrostAt(placement, window.devicePixelRatio, atScreenEdge(placement, moving || hovering)),
          ...hiddenStyle(placement, window.devicePixelRatio, reduced),
        }}
        onContextMenu={(event) => {
          openMenu(event, false);
        }}
        onKeyDown={onKeyDown}
        // A press anywhere on the dock closes an open menu, as on the
        // taskbar; a right-click opens one instead.
        onPointerDown={(event) => {
          if (event.button !== 2) {
            const target = event.target instanceof Element ? event.target : null;
            const onIcon = target?.closest("[data-icon-id]") != null;
            void core.dockPressed(onIcon, openerOf(target));
          }
        }}
      >
        <span ref={glow} className="dock-glow" aria-hidden="true" />
        {probe && <span className="dock-probe" aria-hidden="true" />}
        <Apps core={core} edge={placement.edge} onRaised={onRaised} onWidgetsBehind={setWidgetsBehind} />
        {widgets && <DockWidgets core={widgets} side={onSide(placement.edge)} behind={widgetsBehind} />}
        {tray && <Tray core={tray} side={onSide(placement.edge)} />}
        <ShowDesktop core={core} />
      </nav>
    </div>
  );
}
