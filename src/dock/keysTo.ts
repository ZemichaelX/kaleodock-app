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

/**
 * The app each group's last Win+T focused, while the page keeps the
 * keyboard: once the keyboard leaves the dock (another window, or one of
 * Kaleo's menus or panels), the page forgets its place, and the next Win+T
 * starts from the first app (the orchestrator's rule, 23 Dec 2026).
 */
let lastFocused = new WeakMap<HTMLElement, HTMLButtonElement>();
let forgetting = false;

/** Forgets every place once the page has lost the keyboard. Set up once. */
function forgetWhenLeft() {
  if (forgetting) return;
  forgetting = true;
  window.addEventListener("blur", () => {
    whenPageLeft(() => {
      lastFocused = new WeakMap();
    });
  });
}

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

/** The app buttons in dock order, then "More apps"; Start and Search left out. */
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
  forgetWhenLeft();
  if (to === "firstApp" || to === "nextApp") {
    // Win+T with the dock still in front from the last one moves on from
    // the app the keyboard is on, or the one the last Win+T focused;
    // otherwise, as the taskbar does, the first app. The core says which
    // (it asks Windows what is in front): the page's own focus can't, as
    // the core focusing the web view again blurs it for a moment.
    const apps = appButtons(list);
    const from =
      to === "firstApp"
        ? undefined
        : (apps.find((button) => button === document.activeElement) ??
          lastFocused.get(list));
    const at = from === undefined ? -1 : apps.indexOf(from);
    const target =
      apps[(at + 1) % Math.max(1, apps.length)] ??
      list.querySelector<HTMLButtonElement>("button.app");
    if (!target) return;
    // The ring ends once focus leaves the apps (another app in front, too).
    ringUntilLeft(list);
    lastFocused.set(list, target);
    target.focus({ focusVisible: true });
    return;
  }
  if (to === "tray") {
    const tray =
      list.parentElement?.querySelector<HTMLElement>(":scope > .tray");
    // The Hidden icons chevron comes first when it shows.
    // The sound tile has two buttons and draws one, which alone can take it.
    const target = [
      ...(tray?.querySelectorAll<HTMLButtonElement>("button.overflow, button.tile, .tile button") ?? []),
    ].find((button) => getComputedStyle(button).display !== "none");
    if (!tray || !target) return;
    ringUntilLeft(tray);
    target.focus({ focusVisible: true });
    return;
  }
  const slot = [...list.querySelectorAll<HTMLElement>("li[data-slot]")].find(
    (element) => element.dataset.slot === to.appMenu,
  );
  // An app without room in the dock has its menu beside "More apps".
  const button = (slot ?? list).querySelector<HTMLButtonElement>(slot ? "button.app" : "button.app-more");
  if (!button) return;
  ringUntilLeft(list);
  button.focus({ focusVisible: true });
  void core.openAppMenu(to.appMenu, restingSlotPx(button), true, false);
}
