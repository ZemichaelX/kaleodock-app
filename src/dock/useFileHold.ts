import { useEffect } from "react";
import type { PxRect } from "../ipc/bindings";
import type { DockCore } from "../ipc/core";
import { slotPx } from "./usePreviewTrigger";

/** Slots of the apps' list that are no app: Start, Search and "More apps" (Apps.tsx). */
const NO_APP = new Set(["start", "search", "more"]);

/** The app whose icon is at a point of the page (CSS pixels), with its slot as drawn. */
export function iconAt(x: number, y: number): { key: string; anchor: PxRect } | null {
  const slot = document.elementFromPoint(x, y)?.closest<HTMLElement>("li[data-slot]");
  const button = slot?.querySelector(":scope > button.app");
  const key = slot?.dataset.slot;
  return button && key && !NO_APP.has(key) ? { key, anchor: slotPx(button) } : null;
}

/**
 * A file dragged over the dock: the core says where it is, and this says
 * which app's icon it is on, once per change. The core does the rest: a
 * rest of about 600 ms on a running app brings its window forward, or
 * opens its previews when it has several (`drag_hold.rs`).
 *
 * The page hears no pointer while another program drags, so no icon grows,
 * lights up or shows its name meanwhile, and nothing is drawn here either:
 * the icons stand still while a file passes over them.
 */
export function useFileHold(core: Pick<DockCore, "onFileOver" | "fileOnIcon">): void {
  const { onFileOver, fileOnIcon } = core;
  useEffect(() => {
    if (!onFileOver || !fileOnIcon) return undefined;
    let live = true;
    let stop: (() => void) | undefined;
    // The icon last told of: moving about on one icon says nothing new.
    let last: string | null = null;
    // The file's visit to the dock that icon was told for. Each word says
    // which visit it is about, so the core can tell a late word about an
    // earlier visit from one about this (KD-313).
    let visit = 0;
    void onFileOver((at) => {
      if (!live) return;
      if (!at) {
        // Left or dropped. The file is on no icon now, and the page says
        // so, about the visit that just ended: a word about an icon that
        // is still on its way to the core is then not the last one.
        if (last !== null) void fileOnIcon(null, null, visit);
        last = null;
        return;
      }
      const icon = iconAt(at.x, at.y);
      const key = icon?.key ?? null;
      // A new visit starts fresh, also on the icon the last one ended on.
      if (key === last && at.visit === visit) return;
      const fresh = at.visit !== visit;
      visit = at.visit;
      // Coming back over plain glass says nothing: no icon then, none now.
      if (fresh && key === null && last === null) return;
      last = key;
      void fileOnIcon(key, icon?.anchor ?? null, visit);
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [onFileOver, fileOnIcon]);
}
