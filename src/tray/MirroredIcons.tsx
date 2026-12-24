import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent } from "react";
import { createPortal } from "react-dom";
import type { IconSlot, MirroredIcon, PxRect, TrayCore } from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { Icon as KitsetIcon } from "../design/Icon";
import { TOOLTIP_DWELL_MS } from "../dock/usePreviewTrigger";
import { cells, lineIndex, placedLabel, shortName, step } from "./iconPlaces";
import { useIconDrag } from "./useIconDrag";
import "./IconDrag.css";

/** The last place in a list. */
const LAST = 2 ** 32 - 1;

/** A tooltip's lines as one line, for Narrator: "Steam, Online". */
export function iconLabel(name: string): string {
  return name
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line !== "")
    .join(", ");
}

/** The element's rectangle in the dock window, in physical pixels. */
function anchorOf(element: Element): PxRect {
  const rect = element.getBoundingClientRect();
  const scale = window.devicePixelRatio;
  return {
    x: Math.round(rect.left * scale),
    y: Math.round(rect.top * scale),
    width: Math.round(rect.width * scale),
    height: Math.round(rect.height * scale),
  };
}

const vertical = (element: Element) => getComputedStyle(element).flexDirection === "column";

/**
 * An icon's still picture, or its tooltip's first letter in a well.
 *
 * `onDock`: the picture stands on the dock's own glass. A glyph in one ink
 * that can't be seen there (a light icon made for Windows' dark taskbar,
 * on a light dock) gets the neutral the core names behind it
 * (`icon.well`).
 *
 * `inList`: the picture stands on a tile of Hidden icons, which is almost
 * its panel's tone. There the glyph is faint on a list of its own tone
 * (`icon.listFaint`), and the list's style backs it with the tone's ink
 * (KD-192). The drag ghost has a tile of its own and passes neither.
 */
export function IconPicture({
  icon,
  className,
  onDock = false,
  inList = false,
}: {
  icon: MirroredIcon;
  className: string;
  onDock?: boolean;
  inList?: boolean;
}) {
  const well = onDock ? (icon.well ?? undefined) : undefined;
  return icon.picture ? (
    <img
      className={className}
      src={icon.picture}
      alt=""
      draggable={false}
      data-well={well}
      // The well is the ink of the tone it names the opposite of: the dark
      // well is the light tone's ink, the light well the dark tone's.
      data-tone={well === undefined ? undefined : well === "dark" ? "light" : "dark"}
      data-faint={inList ? (icon.listFaint ?? undefined) : undefined}
    />
  ) : (
    <span className={`${className} mirror-blank`} aria-hidden="true">
      {iconLabel(icon.name).slice(0, 1)}
    </span>
  );
}

/** The icon under the pointer while it is dragged (Figma "Tray drag ghost" 831:38176). */
export function IconGhost({ icon, at }: { icon: MirroredIcon | undefined; at: { x: number; y: number } | null }) {
  if (!icon || !at) return null;
  return createPortal(
    <span className="icon-ghost" style={{ left: at.x, top: at.y }} aria-hidden="true">
      <IconPicture icon={icon} className="icon-ghost-picture" />
    </span>,
    document.body,
  );
}

function Icon({
  icon,
  core,
  onMove,
}: {
  icon: MirroredIcon;
  core: TrayCore;
  onMove: (event: KeyboardEvent<HTMLElement>, icon: MirroredIcon) => void;
}) {
  const timer = useRef(0);
  const shown = useRef(false);
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
      if (shown.current) void core.hideTooltip();
    },
    [core],
  );
  const hide = () => {
    window.clearTimeout(timer.current);
    if (shown.current) {
      shown.current = false;
      void core.hideTooltip();
    }
  };
  const rest = (event: PointerEvent<HTMLElement>) => {
    const element = event.currentTarget;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      shown.current = true;
      void core.showIconTooltip(icon.id, anchorOf(element));
    }, TOOLTIP_DWELL_MS);
  };
  // The app's own menu, never the dock's as well.
  const openMenu = (event: { preventDefault(): void; stopPropagation(): void }) => {
    event.preventDefault();
    event.stopPropagation();
    hide();
    void core.clickTrayIcon(icon.id, true);
  };
  const label = iconLabel(icon.name);
  return (
    <button
      type="button"
      className="mirror"
      data-icon-id={icon.id}
      aria-label={label || "App icon"}
      onPointerEnter={rest}
      onPointerLeave={hide}
      onPointerDownCapture={hide}
      onClick={() => {
        void core.clickTrayIcon(icon.id, false);
      }}
      onContextMenu={openMenu}
      onKeyDown={(event) => {
        if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) openMenu(event);
        else onMove(event, icon);
      }}
    >
      <IconPicture icon={icon} className="mirror-picture" onDock />
    </button>
  );
}

/**
 * Other apps' icons from Windows' notification area (Steam, OneDrive,
 * Discord), mirrored before the tray tiles as bare icons (Figma 833:39939),
 * after the chevron that opens Hidden icons (Figma 834:40816). A click
 * goes to the app as a click on its icon; the right button opens the
 * app's own menu. The pictures are still: Windows doesn't share live ones.
 * Only icons turned on in Windows' Settings > Taskbar > Other system tray
 * icons are here; which of them show in the dock and which in Hidden
 * icons is Kaleo's own list. Drag an icon along the dock, onto the
 * chevron or into Hidden icons; Alt+Shift and an arrow moves it one place.
 * The dock sets `data-dropped` on the ones it has no room for: they are in
 * Hidden icons until it has.
 */
export function MirroredIcons({ core, hiddenOpen }: { core: TrayCore; hiddenOpen: boolean }) {
  const icons = useCoreValue(core.getTrayIcons, core.onTrayIcons);
  const group = useRef<HTMLDivElement>(null);
  const chevron = useRef<HTMLButtonElement>(null);
  const [announcement, setAnnouncement] = useState("");
  // The other icons' centres along the dock, measured as a drag reaches it.
  const centres = useRef<{ id: number; along: number[] } | null>(null);

  const shown = (icons ?? []).filter((icon) => !icon.hidden);

  const slotAt = (x: number, y: number, dragged: number): IconSlot | null => {
    const element = group.current;
    const button = chevron.current;
    if (!element || !button) return null;
    const box = button.getBoundingClientRect();
    if (x >= box.left && x < box.right && y >= box.top && y < box.bottom) return { hidden: true, index: LAST };
    const down = vertical(element);
    if (centres.current?.id !== dragged) {
      const others = element.querySelectorAll<HTMLElement>("[data-icon-id]:not([data-dropped])");
      centres.current = {
        id: dragged,
        along: Array.from(others)
          .filter((other) => Number(other.dataset.iconId) !== dragged)
          .map((other) => {
            const rect = other.getBoundingClientRect();
            return down ? rect.top + rect.height / 2 : rect.left + rect.width / 2;
          }),
      };
    }
    return { hidden: false, index: lineIndex(centres.current.along, down ? y : x) };
  };

  const drag = useIconDrag({
    window: "dock",
    core,
    icons,
    slotAt,
    onStart: () => void core.hideTooltip(),
  });
  useEffect(() => {
    if (drag.dragged === null) centres.current = null;
  }, [drag.dragged]);

  // An icon resting on the chevron mid-drag opens Hidden icons, as on the
  // taskbar.
  const onChevron = drag.own && drag.slot?.hidden === true;
  useEffect(() => {
    if (!onChevron || hiddenOpen) return;
    const timer = window.setTimeout(() => {
      if (chevron.current) void core.openHiddenIcons(anchorOf(chevron.current), false, true);
    }, TOOLTIP_DWELL_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [onChevron, hiddenOpen, core]);

  if (!icons || icons.length === 0) return null;

  const move = (event: KeyboardEvent<HTMLElement>, icon: MirroredIcon) => {
    if (!event.altKey || !event.shiftKey) return;
    const down = group.current ? vertical(group.current) : false;
    const back = down ? "ArrowUp" : "ArrowLeft";
    const ahead = down ? "ArrowDown" : "ArrowRight";
    if (event.key !== back && event.key !== ahead) return;
    event.preventDefault();
    event.stopPropagation();
    const slot = step(icons, icon.id, event.key === ahead);
    if (!slot) return;
    // No further than the last one there is room for: it would leave the
    // dock with the keyboard on it.
    const room = group.current?.querySelectorAll("[data-icon-id]:not([data-dropped])").length ?? 0;
    if (!slot.hidden && slot.index >= room) return;
    void core.placeTrayIcon(icon.id, slot);
    const count = icons.filter((other) => other.hidden === slot.hidden).length + (slot.hidden ? 1 : 0);
    setAnnouncement(placedLabel(shortName(icon), slot, count));
    // Hidden, it leaves the dock: the keyboard stays on the chevron.
    if (slot.hidden) chevron.current?.focus();
  };

  // The order to draw: a dropped icon where it landed until the core's
  // list comes; a dragged one as a dashed place.
  let list = shown;
  if (drag.landed) {
    const landed = icons.find((icon) => icon.id === drag.landed?.id);
    list = list.filter((icon) => icon.id !== drag.landed?.id);
    if (landed && !drag.landed.slot.hidden) list.splice(drag.landed.slot.index, 0, landed);
  }
  const from = shown.findIndex((icon) => icon.id === drag.dragged);
  const at = drag.slot && !drag.slot.hidden ? drag.slot.index : drag.own ? from : null;
  const drawn = cells(list, drag.dragged, at);
  const dragged = icons.find((icon) => icon.id === drag.dragged);

  return (
    <div
      ref={group}
      className="mirrors"
      role="group"
      aria-label="Other apps' icons"
      data-dragging={drag.dragged !== null ? "" : undefined}
      {...drag.handlers}
    >
      <button
        ref={chevron}
        type="button"
        className="overflow"
        aria-label="Show hidden icons"
        aria-expanded={hiddenOpen}
        data-panel={hiddenOpen ? "open" : undefined}
        data-opener="overflow"
        data-drop={drag.slot?.hidden ? "" : undefined}
        onClick={(event: MouseEvent<HTMLButtonElement>) => {
          void core.openHiddenIcons(anchorOf(event.currentTarget), event.detail === 0, false);
        }}
      >
        <KitsetIcon name="chevron-up" className="overflow-glyph" />
      </button>
      {drawn.map((cell) =>
        cell.kind === "icon" ? (
          <Icon key={cell.icon.id} icon={cell.icon} core={core} onMove={move} />
        ) : (
          <span key={`place-${String(cell.id)}`} className="mirror-place" aria-hidden="true" />
        ),
      )}
      <IconGhost icon={dragged} at={drag.ghost} />
      <span className="tray-status" role="status" aria-live="polite">
        {announcement}
      </span>
    </div>
  );
}
