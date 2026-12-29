import { useEffect, useRef, useState } from "react";
import type { MouseEvent, PointerEvent } from "react";
import { dockFrostAt } from "../glass/place";
import { useTrayBegins } from "../glass/tray";
import type { DockCore, DockWidgetsCore, TrayCore } from "../ipc/core";
import { Tray } from "../tray/Tray";
import { Apps } from "./Apps";
import { DockWidgets } from "./DockWidgets";
import type { DockEditCore } from "../edit/core";
import { EditingDock, useDockEdited } from "./editing";
import { ShowDesktop } from "./ShowDesktop";
import { timeFirstFrame } from "./firstFrame";
import { atScreenEdge, glassStyle, hiddenStyle, onSide } from "./glassLayout";
import { tabStays, useKeysOnNothing } from "./keysStay";
import type { Press } from "./keysStay";
import { openerOf } from "./opener";
import { useAutoHide } from "./useAutoHide";
import { useGlassMove } from "./useGlassMove";
import { useDrawnOnScreen } from "./useDrawnOnScreen";
import { usePatches } from "./patches";
import { usePlacement } from "./usePlacement";
import { usePulse } from "./usePulse";
import { useRaised } from "./useRaised";
import { useReducedMotion } from "./useReducedMotion";
import { useFitReport, useViewport } from "./useViewport";
import "./Dock.css";

interface DockProps {
  core: DockCore;
  /** The tray tiles at the dock's end; left out, the dock shows only apps. */
  tray?: TrayCore;
  /** The widgets pinned to the dock, between the apps and the tray. */
  widgets?: DockWidgetsCore;
  /** Measurement build only: a slot that magnifies on hover, to time it. */
  probe?: boolean;
  /** Edit dock (KD-417): while its panel is open there are minuses, and nothing opens. */
  edit?: DockEditCore;
}

/** The keys that are Edit dock's own while the keyboard is on the dock. */
function onEditKey(event: Press, editing: DockEditCore): boolean {
  if (event.key === "Escape") editing.close();
  else if (event.key === "F6") editing.keysToPanel();
  else if (event.key.toLowerCase() === "z" && event.ctrlKey && !event.altKey && !event.shiftKey) editing.undo();
  else return false;
  event.preventDefault();
  return true;
}

/** The dock bar: the glass, the apps on it, pinned widgets and the tray tiles at its end. */
export function Dock({ core, tray, widgets, probe = false, edit }: DockProps) {
  const placement = usePlacement(core);
  const { editing, said } = useDockEdited(edit);
  useDrawnOnScreen(core.ready);
  const glass = useRef<HTMLElement>(null);
  const moving = useGlassMove(placement, glass, core.settled);
  useTrayBegins(glass, placement.edge === "left" || placement.edge === "right", core.reportTray);
  const reduced = useReducedMotion();
  useAutoHide(placement, glass, core.slid, reduced);
  const patches = useRef<HTMLSpanElement>(null);
  usePatches(core, glass, patches, onSide(placement.edge));
  const band = useRef<HTMLDivElement>(null);
  const glow = useRef<HTMLSpanElement>(null);
  usePulse(core, band, glow);
  const onRaised = useRaised(core, glass);
  // The size of the band, the box the glass is placed in, with its
  // fraction: at 125% a whole number put the glass a pixel off (KD-265).
  const page = useViewport(band, placement);
  useFitReport(core.reportPageFit, band, placement, page);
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

  const openMenu = (event: Pick<MouseEvent, "preventDefault">, keyboard: boolean) => {
    event.preventDefault();
    if (!editing) void core.openMenu(keyboard);
  };

  const onKeyDown = (event: Press) => {
    if (editing && onEditKey(event, editing)) return;
    if (event.key === "Tab" && glass.current) tabStays(event, glass.current, editing?.keysToPanel);
    else if (event.key === "F6") {
      event.preventDefault();
      void core.keysOn("dock", event.shiftKey);
    } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event, true);
    // Esc gives the keyboard back from everything on the dock. The apps do
    // so themselves, unless one is being moved.
    else if (event.key === "Escape" && !(event.target instanceof Element && event.target.closest(".apps"))) {
      if (event.target instanceof HTMLElement) event.target.blur();
      void core.returnKeyboard();
    }
  };
  useKeysOnNothing(onKeyDown);

  return (
    <EditingDock value={editing}>
    <div
      ref={band}
      className="dock-band"
      data-edge={placement.edge}
      data-size={placement.size}
      data-editing={editing ? "" : undefined}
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
        <span ref={patches} className="dock-patches" aria-hidden="true" />
        <span ref={glow} className="dock-glow" aria-hidden="true" />
        {probe && <span className="dock-probe" aria-hidden="true" />}
        <Apps core={core} edge={placement.edge} onRaised={onRaised} onWidgetsBehind={setWidgetsBehind} />
        {widgets && <DockWidgets core={widgets} side={onSide(placement.edge)} behind={widgetsBehind} />}
        {tray && <Tray core={tray} side={onSide(placement.edge)} />}
        <ShowDesktop core={core} />
        {editing && (
          <span className="edit-status" role="status" aria-live="polite">
            {said}
          </span>
        )}
      </nav>
    </div>
    </EditingDock>
  );
}
