import { useEffect, useState } from "react";
import type { GlassLook } from "../ipc/core";

/** How a window that lies over other programs' windows hears its look. */
export interface LookCore {
  /**
   * The window's own look: the tone of what is behind it on screen, and
   * whether that patch needs the guard fill. Such a window is over other
   * programs' windows, so the dock's tone (from the wallpaper) is not its
   * own. Without it the page keeps the tone the window was given.
   */
  onLook?: (listener: (look: GlassLook) => void) => Promise<() => void>;
  /** The page has drawn with the look it was last told: the window may show. */
  lookDrawn?: () => Promise<void>;
}

/**
 * The look the core picked from what is behind the window. Each one is
 * drawn (the attributes are on the root and a frame has passed) before
 * the core hears of it, because a show waits for that: the window never
 * shows in one tone and turns to another. The Island does the same
 * (src/island/Island.tsx), in its own file so that this page does not
 * load the Island's.
 */
export function useLook({ onLook, lookDrawn }: LookCore): GlassLook | null {
  const [look, setLook] = useState<GlassLook | null>(null);
  useEffect(() => {
    if (!onLook) return undefined;
    let live = true;
    let stop: (() => void) | null = null;
    void onLook((next) => {
      if (live) setLook(next);
    }).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [onLook]);
  useEffect(() => {
    if (!look || !lookDrawn) return undefined;
    // After the frame that carries it.
    const frame = requestAnimationFrame(() => {
      void lookDrawn().catch(() => undefined);
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [look, lookDrawn]);
  return look;
}
