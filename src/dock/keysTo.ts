import type { DockCore, KeysTo } from "../ipc/core";
import { restingSlotPx } from "./usePreviewTrigger";

/**
 * Shows the focus ring in `group` at once ([data-keys]) until focus leaves
 * it or the pointer presses in it: browsers only draw focus-visible after a
 * key press in the page, and the shortcut was pressed outside it.
 */
export function ringUntilLeft(group: HTMLElement) {
  group.dataset.keys = "";
  const done = (event: Event) => {
    if (
      event instanceof FocusEvent &&
      event.relatedTarget instanceof Node &&
      group.contains(event.relatedTarget)
    ) {
      return;
    }
    delete group.dataset.keys;
    group.removeEventListener("focusout", done);
    group.removeEventListener("pointerdown", done);
  };
  group.addEventListener("focusout", done);
  group.addEventListener("pointerdown", done);
}

/** The app buttons in dock order, Start and Search left out. */
function appButtons(list: HTMLUListElement): HTMLButtonElement[] {
  return [
    ...list.querySelectorAll<HTMLButtonElement>("button.app:not(.app-start):not(.app-search)"),
  ];
}

/**
 * Where a taskbar shortcut puts the keyboard (Win+T, Win+B, Win+Alt+N),
 * with the dock already in front. `list` is the apps list; the tray sits
 * beside it on the glass.
 */
export function keysTo(
  list: HTMLUListElement,
  to: KeysTo,
  core: Pick<DockCore, "openAppMenu">,
): void {
  if (to === "nextApp") {
    // Win+T again moves on from the app the last one focused; otherwise,
    // as the taskbar does, the first app.
    const apps = appButtons(list);
    const at =
      list.dataset.keys === undefined
        ? -1
        : apps.findIndex((button) => button === document.activeElement);
    const target =
      apps[(at + 1) % Math.max(1, apps.length)] ??
      list.querySelector<HTMLButtonElement>("button.app");
    if (!target) return;
    // Cleared once focus leaves the apps (another app in front, too), so
    // the next Win+T starts at the first app again, as the taskbar's does.
    ringUntilLeft(list);
    target.focus({ focusVisible: true });
    return;
  }
  if (to === "tray") {
    const tray =
      list.parentElement?.querySelector<HTMLElement>(":scope > .tray");
    // The Hidden icons chevron comes first when it shows.
    const target = tray?.querySelector<HTMLButtonElement>(
      "button.overflow, button.tile, .tile button",
    );
    if (!tray || !target) return;
    ringUntilLeft(tray);
    target.focus({ focusVisible: true });
    return;
  }
  const slot = [...list.querySelectorAll<HTMLElement>("li[data-slot]")].find(
    (element) => element.dataset.slot === to.appMenu,
  );
  const button = slot?.querySelector<HTMLButtonElement>("button.app");
  if (!button) return;
  ringUntilLeft(list);
  button.focus({ focusVisible: true });
  void core.openAppMenu(to.appMenu, restingSlotPx(button), true, false);
}
