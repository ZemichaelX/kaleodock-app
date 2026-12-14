import { useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { IconCore, IconSlot, MirroredIcon } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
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

/**
 * Hidden icons (Figma 462:27334), in the tray's panel: other apps' icons
 * the user keeps out of the dock, in rows of three wells, with how many
 * there are. A click or the right button reaches the app as in the dock.
 * Drag an icon onto the dock to put it back, or in here from the dock to
 * hide it; Alt+Shift and an arrow moves it one place, and on from the
 * last place back into the dock.
 */
export function HiddenIcons({ core }: { core: IconCore }) {
  const icons = useCoreValue(core.getTrayIcons, core.onTrayIcons);
  const grid = useRef<HTMLDivElement>(null);
  const [announcement, setAnnouncement] = useState("");
  const hidden = (icons ?? []).filter((icon) => icon.hidden);

  const slotAt = (x: number, y: number, dragged: number): IconSlot | null => {
    const element = grid.current;
    if (!element) return null;
    const box = element.getBoundingClientRect();
    const count = hidden.filter((icon) => icon.id !== dragged).length;
    return { hidden: true, index: gridIndex(x - box.left, y - box.top, count) };
  };

  const drag = useIconDrag({ window: "hidden", core, icons, slotAt });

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
  let list = hidden;
  if (drag.landed) {
    const landed = (icons ?? []).find((icon) => icon.id === drag.landed?.id);
    list = list.filter((icon) => icon.id !== drag.landed?.id);
    if (landed && drag.landed.slot.hidden) list.splice(drag.landed.slot.index, 0, landed);
  }
  const from = hidden.findIndex((icon) => icon.id === drag.dragged);
  const at = drag.slot?.hidden ? drag.slot.index : drag.own ? from : null;
  const drawn = cells(list, drag.dragged, at);
  const dragged = (icons ?? []).find((icon) => icon.id === drag.dragged);
  const caption = hiddenCaption(
    hidden.length,
    dragged ? { name: shortName(dragged), out: drag.own } : null,
  );

  return (
    <div className="hidden-icons">
      <div className="hidden-head">
        <span className="hidden-title">Hidden icons</span>
        <span className="hidden-count">{drawn.length}</span>
      </div>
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
              <IconPicture icon={cell.icon} className="hidden-picture" />
            </button>
          ) : (
            <span key={`place-${String(cell.id)}`} className="hidden-place" aria-hidden="true" />
          ),
        )}
      </div>
      <p className="hidden-caption">{caption}</p>
      <IconGhost icon={dragged} at={drag.ghost} />
      <span className="hidden-status" role="status" aria-live="polite">
        {announcement}
      </span>
    </div>
  );
}
