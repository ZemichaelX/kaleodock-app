import type { PanelOpener } from "../ipc/core";

const openers: readonly PanelOpener[] = [
  "battery",
  "wifi",
  "sound",
  "clock",
  "overflow",
  "search",
  "bell",
  "shelf",
  "language",
  "moreApps",
];

/**
 * The tile or chevron a press landed on (`data-opener`), if any. The core
 * keeps a panel, or the More apps menu, open when the press is on what opened it, whose click
 * then closes it; it goes by name, not place, as the chevron shifts when
 * an icon leaves the dock.
 */
export function openerOf(target: Element | null): PanelOpener | null {
  const named = target?.closest("[data-opener]")?.getAttribute("data-opener");
  return openers.find((opener) => opener === named) ?? null;
}
