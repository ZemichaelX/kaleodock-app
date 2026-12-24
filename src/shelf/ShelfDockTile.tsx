import type { Frame } from "../widgets/local/tiles";
import { ShelfTile } from "./ShelfTile";
import { useShelf, useShelfDrop } from "./shelfCore";
import type { ShelfCore } from "./shelfCore";
import type { ShelfView } from "./types";

// The File shelf's tile in the dock, on the core. In a file of its own so
// the dock's tiles load no widget with it.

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
  tileId,
  view: fixed,
}: {
  core: ShelfCore;
  frame: Frame;
  /** Opens the flyout. Missing, the core's own flyout opens above the tile, where it has one. */
  onOpen?: () => void;
  /** The pinned widget's id: the dock marks its tile with it (`data-widget-id`). */
  tileId?: number;
  view?: ShelfView;
}) {
  const tile = () => (tileId === undefined ? null : document.querySelector(`[data-widget-id="${String(tileId)}"]`));
  const { openFlyout } = core;
  const flyout = openFlyout
    ? () => {
        const element = tile();
        if (!element) return;
        const box = element.getBoundingClientRect();
        const scale = window.devicePixelRatio || 1;
        // A press the keyboard made leaves the focus ring on the tile:
        // the flyout's first control then takes the focus.
        openFlyout(
          {
            x: Math.round(box.left * scale),
            y: Math.round(box.top * scale),
            width: Math.round(box.width * scale),
            height: Math.round(box.height * scale),
          },
          element.matches(":focus-visible"),
        );
      }
    : undefined;
  const { view, actions } = useShelf(core, fixed, onOpen ?? flyout);
  // Files dropped on the tile are parked.
  useShelfDrop(core, tile);
  return frame({
    label: shelfLabel(view),
    opener: "shelf",
    ...(actions.open ? { onPress: actions.open } : {}),
    children: view ? <ShelfTile view={view} /> : null,
  });
}
