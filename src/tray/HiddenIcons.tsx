import { GLIDING } from "../control/gliding";
import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { IconCore, IconSlot, MirroredIcon } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { useHalfRow } from "../notifications/halfRow";
import { keepLastSize, lastSize } from "../notifications/lastSize";
import { cells, gridIndex, placedLabel, shortName, step } from "./iconPlaces";
import { IconGhost, IconPicture, iconLabel } from "./MirroredIcons";
import { useIconDrag } from "./useIconDrag";
import "./IconDrag.css";
import "./HiddenIcons.css";

/** The line under the icons (Figma 462:27334): what a drag will do. */
export function hiddenCaption(count: number, dragging: { name: string; out: boolean } | null): string {
  if (dragging) return dragging.out ? `Drop on the dock to pin ${dragging.name}` : `Drop here to hide ${dragging.name}`;
  return count === 0 ? "Drag an icon here to hide it" : "Drag an icon onto the dock to pin it";
}

/** The name the icons' last size is kept under (notifications/lastSize.ts). */
const LAST = "hidden-icons";

/**
 * Hidden icons (Figma 462:27334), in the tray's panel: other apps' icons
 * the dock has no room for, then the ones the user keeps out of it, in rows
 * of three wells, with how many there are. A click or the right button reaches the app as in the dock.
 * Drag an icon onto the dock to put it back, or in here from the dock to
 * hide it; Alt+Shift and an arrow moves it one place, and on from the
 * last place back into the dock.
 *
 * With more rows than the room beside the dock holds, the icons scroll
 * inside the panel and half of the next row shows (KD-115). Until the
 * icons have answered, their place is as tall as it was the last time and
 * no count is shown, so the panel doesn't open small and then jump.
 */
export function HiddenIcons({ core }: { core: IconCore }) {
  const icons = useCoreValue(core.getTrayIcons, core.onTrayIcons);
  const grid = useRef<HTMLDivElement>(null);
  const rows = useRef<HTMLDivElement>(null);
  const [announcement, setAnnouncement] = useState("");
  const reading = icons === null;
  // What it looked like the last time, read once as the panel opens.
  const [last] = useState(() => lastSize(LAST));
  useHalfRow(rows, ".hidden-icon, .hidden-place");
  const hidden = (icons ?? []).filter((icon) => icon.hidden);
  /** In the dock's own order, at its end: no room for them there now. */
  const behind = (icons ?? []).filter((icon) => icon.behind);
  /** How many of those are drawn before the hidden ones while `dragged` is. */
  const before = (dragged: number | null) => behind.filter((icon) => icon.id !== dragged).length;

  const slotAt = (x: number, y: number, dragged: number): IconSlot | null => {
    const element = grid.current;
    if (!element) return null;
    const box = element.getBoundingClientRect();
    const first = before(dragged);
    const count = first + hidden.filter((icon) => icon.id !== dragged).length;
    return { hidden: true, index: Math.max(0, gridIndex(x - box.left, y - box.top, count) - first) };
  };

  /** On the panel's card: its window has clear room beside it. */
  const inside = (x: number, y: number) => {
    const card = grid.current?.closest(".cc")?.getBoundingClientRect();
    return card ? x >= card.left && y >= card.top && x < card.right && y < card.bottom : true;
  };

  const drag = useIconDrag({ window: "hidden", core, icons, slotAt, inside });

  const move = (event: KeyboardEvent<HTMLElement>, icon: MirroredIcon) => {
    if (!event.altKey || !event.shiftKey || !icons) return;
    const back = event.key === "ArrowLeft" || event.key === "ArrowUp";
    const ahead = event.key === "ArrowRight" || event.key === "ArrowDown";
    if (!back && !ahead) return;
    event.preventDefault();
    event.stopPropagation();
    const slot = step(icons, icon.id, ahead);
    if (!slot) return;
    void core.placeTrayIcon(icon.id, slot);
    const count = icons.filter((other) => other.hidden === slot.hidden).length + (slot.hidden ? 0 : 1);
    setAnnouncement(placedLabel(shortName(icon), slot, count));
  };

  // A dropped icon where it landed until the core's list comes; a dragged
  // one as a dashed place: where it was while it is over the dock.
  let list = [...behind, ...hidden];
  if (drag.landed) {
    const landed = (icons ?? []).find((icon) => icon.id === drag.landed?.id);
    list = list.filter((icon) => icon.id !== drag.landed?.id);
    if (landed && drag.landed.slot.hidden) list.splice(before(landed.id) + drag.landed.slot.index, 0, landed);
  }
  const from = list.findIndex((icon) => icon.id === drag.dragged);
  const at = drag.slot?.hidden ? before(drag.dragged) + drag.slot.index : drag.own ? from : null;
  const drawn = cells(list, drag.dragged, at);
  const dragged = (icons ?? []).find((icon) => icon.id === drag.dragged);
  const count = list.length;
  const dragging = drag.dragged !== null;
  useEffect(() => {
    // Kept as it settles: after the icons came, and not mid-drag, when a
    // place may be added or gone.
    const element = rows.current;
    if (reading || dragging || !element) return undefined;
    const keep = () => {
      // On the way to another size it has a height it won't keep.
      if (element.closest(`[${GLIDING}]`)) return;
      // Its laid-out height, without the rise and scale the panel opens with.
      const height = element.offsetHeight;
      if (height > 0 || count === 0) keepLastSize(LAST, { height: Math.max(height, 1), count });
    };
    keep();
    const observer = new ResizeObserver(keep);
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [reading, dragging, count]);
  const caption = hiddenCaption(
    reading ? (last?.count ?? 0) : count,
    dragged ? { name: shortName(dragged), out: drag.own } : null,
  );

  return (
    <div className="hidden-icons">
      <div className="hidden-head">
        <span className="hidden-title">Hidden icons</span>
        {reading ? null : <span className="hidden-count">{drawn.length}</span>}
      </div>
      <div
        ref={rows}
        className="hidden-rows half-row-list"
        aria-busy={reading || undefined}
        style={reading && last && last.count > 0 ? { height: `${String(last.height)}px` } : undefined}
      >
        <div
          ref={grid}
          className="hidden-grid"
          role="group"
          aria-label="Hidden icons"
          data-dragging={drag.dragged !== null ? "" : undefined}
          {...drag.handlers}
        >
          {drawn.map((cell) =>
            cell.kind === "icon" ? (
              <button
                key={cell.icon.id}
                type="button"
                className="hidden-icon"
                data-icon-id={cell.icon.id}
                aria-label={iconLabel(cell.icon.name) || "App icon"}
                onClick={() => {
                  void core.clickTrayIcon(cell.icon.id, false);
                }}
                onContextMenu={(event) => {
                  event.preventDefault();
                  void core.clickTrayIcon(cell.icon.id, true);
                }}
                onKeyDown={(event) => {
                  if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
                    event.preventDefault();
                    void core.clickTrayIcon(cell.icon.id, true);
                  } else {
                    move(event, cell.icon);
                  }
                }}
              >
                <IconPicture icon={cell.icon} className="hidden-picture" inList />
              </button>
            ) : (
              <span key={`place-${String(cell.id)}`} className="hidden-place" aria-hidden="true" />
            ),
          )}
        </div>
      </div>
      <p className="hidden-caption">{caption}</p>
      <IconGhost icon={dragged} at={drag.ghost} />
      <span className="hidden-status" role="status" aria-live="polite">
        {announcement}
      </span>
    </div>
  );
}
