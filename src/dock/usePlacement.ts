import { useEffect, useLayoutEffect, useState } from "react";
import { dockPlaced } from "../glass/follow";
import type { DockCore, DockPlacement } from "../ipc/core";
import { followLatest } from "../ipc/latest";

// The window's size is unknown until the core says: 0 makes the glass
// anchor to the page's own sides (see glassLayout's `overreach`).
const initial: DockPlacement = {
  edge: "bottom",
  size: "m",
  reserve: true,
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

  // Drawn in its place by now. A core that hasn't placed the dock yet
  // answers with a window of no size.
  const known = placement.windowWidthPx > 0;
  useLayoutEffect(() => {
    if (known) dockPlaced();
  }, [known]);

  useEffect(() => followLatest(core.onPlacement, core.getPlacement, setPlacement, { early: true }), [core]);

  return placement;
}
