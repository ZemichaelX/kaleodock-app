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
  // The press this page was told of, and left alone.
  let left = false;
  let drops = false;
  const onDown = (event: KeyboardEvent) => {
    left = event.key === "ContextMenu" && !event.defaultPrevented;
  };
  const onUp = (event: KeyboardEvent) => {
    if (event.key !== "ContextMenu") return;
    drops = !left;
    left = false;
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
  // Last on the way down, so it knows whether anything took the press;
  // before anything else on the way up.
  page.addEventListener("keydown", onDown);
  page.addEventListener("keyup", onUp, true);
  page.addEventListener("contextmenu", onMenu, true);
  return () => {
    page.removeEventListener("keydown", onDown);
    page.removeEventListener("keyup", onUp, true);
    page.removeEventListener("contextmenu", onMenu, true);
  };
}
