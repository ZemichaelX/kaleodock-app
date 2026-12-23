import type { WidgetSize } from "../ipc/bindings";
import type { Frame } from "../widgets/local/tiles";
import { ShelfFace, ShelfTile } from "./FileShelf";
import { ShelfFlyout } from "./ShelfFlyout";
import { useShelf } from "./shelfCore";
import type { ShelfCore } from "./shelfCore";
import type { ShelfView } from "./types";

// The File shelf where the app shows it, each on the core: the desktop
// widget, the dock's tile and the tile's flyout. The faces themselves are
// FileShelf.tsx and ShelfFlyout.tsx. Before the core's first answer
// nothing is drawn: an empty shelf is a claim too.

/** The desktop widget (Figma 930:41220), S, M or L. */
export function ShelfWidget({ size, core, view: fixed }: { size: WidgetSize; core: ShelfCore; view?: ShelfView }) {
  const { view, actions } = useShelf(core, fixed);
  if (view === null) return null;
  return <ShelfFace size={size} view={view} actions={actions} />;
}

/** What the tile says to a screen reader: "File shelf, 4 files". */
export function shelfLabel(view: ShelfView | null): string {
  return view ? `File shelf, ${view.count.toLocaleLowerCase()}` : "File shelf";
}

/**
 * The dock's tile (930:41289) in the shell's frame: stacked thumbnails,
 * the count and "files". A press opens the flyout. The frame draws the
 * pill, its menu and its press.
 */
export function ShelfDockTile({
  core,
  frame,
  onOpen,
  view: fixed,
}: {
  core: ShelfCore;
  frame: Frame;
  /** Opens the flyout. Missing where there is none: the tile then only shows. */
  onOpen?: () => void;
  view?: ShelfView;
}) {
  const { view, actions } = useShelf(core, fixed, onOpen);
  return frame({
    label: shelfLabel(view),
    ...(actions.open ? { onPress: actions.open } : {}),
    children: view ? <ShelfTile view={view} /> : null,
  });
}

/** The tile's flyout (930:41301): every file, each with its remove, and Clear all. */
export function ShelfPanel({ core, view: fixed }: { core: ShelfCore; view?: ShelfView }) {
  const { view, actions } = useShelf(core, fixed);
  if (view === null) return null;
  return <ShelfFlyout view={view} actions={actions} />;
}
