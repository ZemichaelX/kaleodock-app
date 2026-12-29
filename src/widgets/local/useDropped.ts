import { useEffect, useRef } from "react";
import type { RefObject } from "react";
import { useDropPlace } from "../../shelf/dropPlaces";
import type { LocalCore } from "./core";

const NO_PLACES = {};

/**
 * The core says where on the page files were dropped, and the widget there
 * takes them: the ref goes on its face. `take` keeps its identity between
 * renders.
 */
export function useDropped(from: LocalCore["files"], take: (() => void) | undefined): RefObject<HTMLDivElement | null> {
  const face = useRef<HTMLDivElement>(null);
  // The core answers a dragged file "copy" over this widget only if it
  // knows where the widget is; a widget that takes nothing is no place.
  useDropPlace(from && take ? from : NO_PLACES, () => face.current);
  useEffect(() => {
    if (!from || !take) return undefined;
    let gone = false;
    let stop: (() => void) | undefined;
    void from
      .dropped((x, y) => {
        const rect = face.current?.getBoundingClientRect();
        if (rect && x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom) take();
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    return () => {
      gone = true;
      stop?.();
    };
  }, [from, take]);
  return face;
}
