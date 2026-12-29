import type { WidgetSize } from "../ipc/bindings";
import { ShelfFace } from "./FileShelf";
import { ShelfFlyout } from "./ShelfFlyout";
import { useRef } from "react";
import { useShelf, useShelfDrop } from "./shelfCore";
import type { ShelfCore } from "./shelfCore";
import type { ShelfView } from "./types";

// The File shelf where the app shows it, each on the core: the desktop
// widget and the dock tile's flyout (the tile itself is ShelfDockTile.tsx,
// which the dock loads without these). The faces themselves are
// FileShelf.tsx and ShelfFlyout.tsx. Before the core's first answer
// nothing is drawn: an empty shelf is a claim too.

/** The desktop widget (Figma 930:41220), S, M or L. */
export function ShelfWidget({ size, core, view: fixed }: { size: WidgetSize; core: ShelfCore; view?: ShelfView }) {
  const { view, actions } = useShelf(core, fixed);
  // Files dropped on the widget are parked.
  const face = useRef<HTMLDivElement>(null);
  useShelfDrop(core, () => face.current);
  if (view === null) return null;
  return <ShelfFace size={size} view={view} actions={actions} face={face} />;
}

/** The tile's flyout (930:41301): every file, each with its remove, and Clear all. */
export function ShelfPanel({
  core,
  view: fixed,
  inPanel = false,
  takeFocus = false,
}: {
  core: ShelfCore;
  view?: ShelfView;
  /** Drawn inside the dock's panel (the popups' window), which is the dialog. */
  inPanel?: boolean;
  /** Opened from the keyboard and on screen: the flyout's first control takes the focus when it is there. */
  takeFocus?: boolean;
}) {
  const { view, actions } = useShelf(core, fixed);
  if (view === null) return null;
  return <ShelfFlyout view={view} actions={actions} inPanel={inPanel} takeFocus={takeFocus} />;
}

// For the popups' window, which loads the flyout only when the tile opens it.
export default ShelfPanel;

export { ShelfDockTile, shelfLabel } from "./ShelfDockTile";
