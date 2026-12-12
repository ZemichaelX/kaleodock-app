import { useEffect, useState } from "react";
import type { DockCore, DockPlacement } from "../ipc/core";

const initial: DockPlacement = {
  edge: "bottom",
  size: "m",
  reserve: true,
  glassPx: 62,
  gapPx: 8,
  grownPx: 0,
  movePx: 0,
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
