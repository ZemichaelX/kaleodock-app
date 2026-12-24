// A fake core for other apps' icons, shared by the dock's and the
// popups' tests.
import { vi } from "vitest";
import type { IconCore, IconDragOver, MirroredIcon } from "../ipc/core";

export function fakeIconCore(icons: MirroredIcon[] | null = []) {
  // Every listener, as the real events have: the icons' own list and
  // whatever else asks to hear of them.
  const iconsListeners = new Set<(next: MirroredIcon[] | null) => void>();
  let dragListener: ((over: IconDragOver | null) => void) | undefined;
  const resolved = () => Promise.resolve();
  const core = {
    getTrayIcons: vi.fn(() => Promise.resolve<MirroredIcon[] | null>(icons)),
    onTrayIcons: vi.fn((next: (icons: MirroredIcon[] | null) => void) => {
      iconsListeners.add(next);
      return Promise.resolve(() => {
        iconsListeners.delete(next);
      });
    }),
    clickTrayIcon: vi.fn<IconCore["clickTrayIcon"]>(resolved),
    placeTrayIcon: vi.fn<IconCore["placeTrayIcon"]>(resolved),
    dragTrayIcon: vi.fn<IconCore["dragTrayIcon"]>(() => Promise.resolve(null)),
    iconDropSlot: vi.fn<IconCore["iconDropSlot"]>(resolved),
    endTrayIconDrag: vi.fn<IconCore["endTrayIconDrag"]>(resolved),
    onIconDragged: vi.fn((next: (over: IconDragOver | null) => void) => {
      dragListener = next;
      return Promise.resolve(() => {
        dragListener = undefined;
      });
    }),
  } satisfies IconCore;
  return {
    core,
    emitIcons: (next: MirroredIcon[] | null) => {
      for (const listener of [...iconsListeners]) listener(next);
    },
    emitDrag: (over: IconDragOver | null) => dragListener?.(over),
  };
}
