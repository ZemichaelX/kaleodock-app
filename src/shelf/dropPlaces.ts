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
// window changes size, and when the core asks, which it does as a file
// comes over the window, in case a place has moved since. Nothing is said
// twice, and nothing runs while no place is on the page.

/** What this asks of the core. */
export interface DropPlacesCore {
  /** The core asks where the places are, as a dragged file comes over this window. */
  placesAsked?: (hear: () => void) => Promise<() => void>;
  /** Every place on this page that takes a dropped file, in physical px; none is an empty list. */
  sayPlaces?: (places: PxRect[]) => void;
}

type Find = () => Element | null;
type Told = Required<DropPlacesCore>;

const finders = new Set<Find>();
let told: Told | null = null;
let said = "[]";
let stop: (() => void) | undefined;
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
    void core
      .placesAsked(say)
      .then((unlisten) => {
        // The last place may have gone, or come again, before this answered.
        if (mine === listening && finders.size > 0) stop = unlisten;
        else unlisten();
      })
      .catch(() => undefined);
    window.addEventListener("resize", say);
  }
  say();
  return () => {
    finders.delete(find);
    say();
    if (finders.size === 0) {
      listening += 1;
      stop?.();
      stop = undefined;
      window.removeEventListener("resize", say);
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
  const { placesAsked, sayPlaces } = core;
  useEffect(() => {
    if (!placesAsked || !sayPlaces) return undefined;
    return add({ placesAsked, sayPlaces }, () => where.current());
  }, [placesAsked, sayPlaces]);
}
