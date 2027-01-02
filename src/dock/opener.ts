import type { PanelOpener } from "../ipc/core";

/** Every one the core knows: one left out here would not compile (KD-676). */
const openers: Record<PanelOpener, true> = {
  battery: true,
  wifi: true,
  sound: true,
  clock: true,
  overflow: true,
  search: true,
  bell: true,
  shelf: true,
  language: true,
  moreApps: true,
  moreWidgets: true,
  start: true,
};

/**
 * The tile or chevron a press landed on (`data-opener`), if any. The core
 * keeps a panel, or the menu of More apps or of the widgets without room,
 * open when the press is on what opened it, whose click then closes it; and
 * Windows' Start when the press is on the Start button. It goes by name,
 * not place, as the chevron shifts when an icon leaves the dock.
 */
export function openerOf(target: Element | null): PanelOpener | null {
  const named = target?.closest("[data-opener]")?.getAttribute("data-opener");
  return named != null && Object.hasOwn(openers, named) ? (named as PanelOpener) : null;
}
