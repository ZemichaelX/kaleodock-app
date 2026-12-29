import type { MouseEvent } from "react";
import { Icon as KitsetIcon } from "../design/Icon";
import type { WindowsTrayCore } from "../ipc/core";

/**
 * Where the dock can't show other apps' tray icons (a Windows with no
 * tray the core can mirror), one tile
 * in their place: the pointer on it brings the Windows taskbar up, with
 * every app's icon, for as long as the pointer is on the tile or on the
 * taskbar, or a menu from it is open. Enter and a tap bring it up too
 * (KD-177): a button, so the keyboard and a finger reach it.
 */
export function WindowsTaskbarTile({ core }: { core: WindowsTrayCore }) {
  return (
    <button
      type="button"
      className="overflow windows-taskbar"
      aria-label="Other apps' icons: show the Windows taskbar"
      onPointerEnter={() => {
        void core.pointer(true);
      }}
      onPointerLeave={() => {
        void core.pointer(false);
      }}
      onClick={(event: MouseEvent<HTMLButtonElement>) => {
        // No pointer made this click when its count is 0: Enter or Space.
        void core.open(event.detail === 0);
      }}
    >
      <KitsetIcon name="chevron-up" className="overflow-glyph" />
    </button>
  );
}
