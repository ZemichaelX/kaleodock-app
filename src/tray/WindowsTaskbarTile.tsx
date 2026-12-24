import { Icon as KitsetIcon } from "../design/Icon";
import type { WindowsTrayCore } from "../ipc/core";

/**
 * Where the dock can't show other apps' tray icons (a Windows with no
 * tray the core can mirror), one tile
 * in their place: the pointer on it brings the Windows taskbar up, with
 * every app's icon, for as long as the pointer is on the tile or on the
 * taskbar, or a menu from it is open.
 */
export function WindowsTaskbarTile({ core }: { core: WindowsTrayCore }) {
  return (
    <span
      className="overflow windows-taskbar"
      role="img"
      aria-label="Other apps' icons: point here to show the Windows taskbar"
      onPointerEnter={() => {
        void core.pointer(true);
      }}
      onPointerLeave={() => {
        void core.pointer(false);
      }}
    >
      <KitsetIcon name="chevron-up" className="overflow-glyph" />
    </span>
  );
}
