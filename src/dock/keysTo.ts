import type { DockCore, KeysTo } from "../ipc/core";
import { restingSlotPx } from "./usePreviewTrigger";

/**
 * Calls `left` once focus that went nowhere turns out to have left the page
 * (another app in front), not just the element. The core focusing the dock's
 * web view again, on a second Win+T while the dock already has the keyboard,
 * blurs the page's element for a moment with the page still holding the
 * keyboard (CI on 5b3b640 and 503050a: the second Win+T went back to the
 * first app).
 */
export function whenPageLeft(left: () => void) {
  setTimeout(() => {
    if (!document.hasFocus()) left();
  }, 0);
}

/** The app each group's last Win+T focused, while its ring lasts. */
const lastFocused = new WeakMap<HTMLElement, HTMLButtonElement>();

/**
 * Shows the focus ring in `group` at once ([data-keys]) until focus leaves
 * it or the pointer presses in it: browsers only draw focus-visible after a
 * key press in the page, and the shortcut was pressed outside it.
 * Focus going nowhere ends it only once the page has lost the keyboard
 * ([`whenPageLeft`]).
 */
export function ringUntilLeft(group: HTMLElement) {
  group.dataset.keys = "";
  const end = () => {
    delete group.dataset.keys;
    lastFocused.delete(group);
    group.removeEventListener("focusout", done);
    group.removeEventListener("pointerdown", done);
  };
  const done = (event: Event) => {
    if (event instanceof FocusEvent) {
      if (event.relatedTarget instanceof Node && group.contains(event.relatedTarget)) {
        return;
      }
      if (event.relatedTarget === null) {
        whenPageLeft(end);
        return;
      }
    }
    end();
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
    const from =
      list.dataset.keys === undefined
        ? undefined
        : (apps.find((button) => button === document.activeElement) ??
          lastFocused.get(list));
    const at = from === undefined ? -1 : apps.indexOf(from);
    const target =
      apps[(at + 1) % Math.max(1, apps.length)] ??
      list.querySelector<HTMLButtonElement>("button.app");
    if (!target) return;
    // Cleared once focus leaves the apps (another app in front, too), so
    // the next Win+T starts at the first app again, as the taskbar's does.
    ringUntilLeft(list);
    lastFocused.set(list, target);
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
