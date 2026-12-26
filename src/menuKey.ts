// One press of the menu key opens one menu.
//
// On Windows the page is told of that key twice: as it goes down (keydown),
// and again as a right-click once it comes up (contextmenu). Taking the
// first doesn't stop the second. The dock's things open their menu on the
// first, and the second then was a second click on what opened it: the menu
// closed before it was seen (KD-489).

/**
 * Drops the right-click that the menu key makes as it comes up, where this
 * page has opened a menu for the press already or the press was another
 * window's. A page that left the press alone still gets it.
 */
export function onePressOneMenu(page: Window): () => void {
  // The menu key's press, if this page was told of it. Whether something
  // took it is read as the key comes up: by then everything has had it, also
  // where one kept it from the rest of the page.
  let press: KeyboardEvent | undefined;
  let drops = false;
  const onDown = (event: KeyboardEvent) => {
    press = event.key === "ContextMenu" ? event : undefined;
  };
  const onUp = (event: KeyboardEvent) => {
    if (event.key !== "ContextMenu") return;
    drops = press?.defaultPrevented ?? true;
    press = undefined;
    if (!drops) return;
    event.preventDefault();
    // The right-click comes with this very event, or not at all: one of the
    // pointer's right after it counts.
    page.setTimeout(() => {
      drops = false;
    });
  };
  const onMenu = (event: Event) => {
    if (!drops) return;
    drops = false;
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  // Before anything else on the page, which could keep them from here.
  page.addEventListener("keydown", onDown, true);
  page.addEventListener("keyup", onUp, true);
  page.addEventListener("contextmenu", onMenu, true);
  return () => {
    page.removeEventListener("keydown", onDown, true);
    page.removeEventListener("keyup", onUp, true);
    page.removeEventListener("contextmenu", onMenu, true);
  };
}
