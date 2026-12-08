import type { KeyboardEvent, MouseEvent } from "react";
import type { DockCore } from "../ipc/core";
import { useFirstPaint } from "./useFirstPaint";
import { usePlacement } from "./usePlacement";
import "./Dock.css";

interface DockProps {
  core: DockCore;
}

/** The dock bar. Step 1 draws the glass; apps arrive in step 2. */
export function Dock({ core }: DockProps) {
  const placement = usePlacement(core);
  useFirstPaint(core.ready);

  const openMenu = (event: MouseEvent | KeyboardEvent) => {
    event.preventDefault();
    void core.openMenu();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event);
  };

  return (
    <div
      className="dock-band"
      data-edge={placement.edge}
      onPointerEnter={() => void core.setActive(true)}
      onPointerLeave={() => void core.setActive(false)}
    >
      <nav className="dock" aria-label="Kaleo Dock" tabIndex={0} onContextMenu={openMenu} onKeyDown={onKeyDown} />
    </div>
  );
}
