import { useEffect, useRef } from "react";
import type { RefObject } from "react";
import type { LocalCore } from "./core";

/**
 * The core says where on the page files were dropped, and the widget there
 * takes them: the ref goes on its face. `take` keeps its identity between
 * renders.
 */
export function useDropped(from: LocalCore["files"], take: (() => void) | undefined): RefObject<HTMLDivElement | null> {
  const face = useRef<HTMLDivElement>(null);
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
