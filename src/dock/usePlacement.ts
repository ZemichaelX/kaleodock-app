import { useEffect, useState } from "react";
import type { DockCore, DockPlacement } from "../ipc/core";

// The window's size is unknown until the core says: 0 makes the glass
// anchor to the page's own sides (see glassLayout's `overreach`).
const initial: DockPlacement = {
  edge: "bottom",
  size: "m",
  reserve: true,
  corners: "rounded",
  radiusPx: 24,
  glassPx: 62,
  gapPx: 8,
  grownPx: 0,
  movePx: 0,
  windowWidthPx: 0,
  windowHeightPx: 0,
  hidden: false,
  changing: false,
};

/** The dock's placement, kept in sync with the core's single copy. */
export function usePlacement(core: DockCore): DockPlacement {
  const [placement, setPlacement] = useState(initial);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    void core
      .onPlacement((next) => {
        if (active) setPlacement(next);
      })
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      });
    void core.getPlacement().then((current) => {
      if (active) setPlacement(current);
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [core]);

  return placement;
}
