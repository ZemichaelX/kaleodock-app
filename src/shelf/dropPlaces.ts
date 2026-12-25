import { useEffect, useRef } from "react";
import type { PxRect } from "../ipc/core";

// Where on this window's page a dropped file is taken: the File shelf's
// tile in the dock, its widget on the desktop. While another program
// drags a file over the window the page hears no pointer, so the core
// answers the drag itself, and it can only say "copy" where a drop does
// something if the page has told it where that is (KD-300). Windows hands
// a drop over only where the last answer was "copy", so a place the core
// does not know of takes no file.
//
// The page says all its places at once: when one comes or goes, when the
// window changes size, when the core asks, which it does as a file comes
// over the window, each time the core says the file has moved, and when
// something on the page has finished sliding. A place can move while a
// file is held: a dock that hides is asked as the file reaches the strip
// at the screen's edge, where its glass still stands off the screen, and
// then slides in with the file never leaving the window (KD-305); icons
// can shift along the dock too. Nothing is said twice, so a file held
// over a page that stands still says nothing, and nothing runs while no
// place is on the page.

/** What this asks of the core. */
export interface DropPlacesCore {
  /** The core asks where the places are, as a dragged file comes over this window. */
  placesAsked?: (hear: () => void) => Promise<() => void>;
  /** The core says a dragged file has moved over this window, where it does (the dock). */
  fileMoved?: (hear: () => void) => Promise<() => void>;
  /** Every place on this page that takes a dropped file, in physical px; none is an empty list. */
  sayPlaces?: (places: PxRect[]) => void;
}

type Find = () => Element | null;
type Told = Required<Pick<DropPlacesCore, "placesAsked" | "sayPlaces">> & Pick<DropPlacesCore, "fileMoved">;

const finders = new Set<Find>();
let told: Told | null = null;
let said = "[]";
let stops: (() => void)[] = [];
let listening = 0;

/** An element's box as the core counts it: the window's physical pixels. */
function boxPx(element: Element): PxRect {
  const box = element.getBoundingClientRect();
  const px = (css: number) => Math.round(css * (window.devicePixelRatio || 1));
  return { x: px(box.left), y: px(box.top), width: px(box.right) - px(box.left), height: px(box.bottom) - px(box.top) };
}

/** Says where the places are now, if that is not what was said last. */
function say(): void {
  if (!told) return;
  const places = [...finders]
    .map((find) => find())
    .filter((element): element is Element => element !== null)
    .map(boxPx)
    .filter((box) => box.width > 0 && box.height > 0);
  const now = JSON.stringify(places);
  if (now === said) return;
  said = now;
  told.sayPlaces(places);
}

function add(core: Told, find: Find): () => void {
  finders.add(find);
  if (finders.size === 1) {
    told = core;
    const mine = ++listening;
    const hears = [core.placesAsked(say), ...(core.fileMoved ? [core.fileMoved(say)] : [])];
    for (const hear of hears) {
      void hear
        .then((unlisten) => {
          // The last place may have gone, or come again, before this answered.
          if (mine === listening && finders.size > 0) stops.push(unlisten);
          else unlisten();
        })
        .catch(() => undefined);
    }
    window.addEventListener("resize", say);
    // A dock sliding in, icons making room: where it ends is where it is.
    window.addEventListener("transitionend", say);
    window.addEventListener("animationend", say);
  }
  say();
  return () => {
    finders.delete(find);
    say();
    if (finders.size === 0) {
      listening += 1;
      for (const stop of stops) stop();
      stops = [];
      window.removeEventListener("resize", say);
      window.removeEventListener("transitionend", say);
      window.removeEventListener("animationend", say);
      told = null;
    }
  };
}

/**
 * This element takes a dropped file: the core answers a dragged file
 * "copy" over it, and "no drop" on the rest of the window. `find` gives
 * the element as it is now; while it gives none, there is no place.
 */
export function useDropPlace(core: DropPlacesCore, find: Find): void {
  const where = useRef(find);
  useEffect(() => {
    where.current = find;
  });
  const { placesAsked, sayPlaces, fileMoved } = core;
  useEffect(() => {
    if (!placesAsked || !sayPlaces) return undefined;
    return add(fileMoved ? { placesAsked, sayPlaces, fileMoved } : { placesAsked, sayPlaces }, () => where.current());
  }, [placesAsked, sayPlaces, fileMoved]);
}
