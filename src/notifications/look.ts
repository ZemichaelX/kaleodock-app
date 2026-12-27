import { useEffect, useState } from "react";
import type { GlassLook } from "../ipc/core";
import { followLatest } from "../ipc/latest";

/** How a window that lies over other programs' windows hears its look. */
export interface LookCore {
  /**
   * The window's own look: the tone of what is behind it on screen, and
   * whether that patch needs the guard fill. Such a window is over other
   * programs' windows, so the dock's tone (from the wallpaper) is not its
   * own. Without it the page keeps the tone the window was given.
   */
  onLook?: (listener: (look: GlassLook) => void) => Promise<() => void>;
  /** The look the core told last, for the page once it listens; null: none yet. */
  getLook?: () => Promise<GlassLook | null>;
  /** The page has drawn with the look it was last told: the window may show. */
  lookDrawn?: () => Promise<void>;
}

const noLook = () => Promise.resolve(null);

/**
 * The look the core picked from what is behind the window. Each one is
 * drawn (the attributes are on the root and a frame has passed) before
 * the core hears of it, because a show waits for that: the window never
 * shows in one tone and turns to another. It asks for the one told before
 * it listened (KD-571). The Island does the same
 * (src/island/Island.tsx), in its own file so that this page does not
 * load the Island's.
 */
export function useLook({ onLook, getLook = noLook, lookDrawn }: LookCore): GlassLook | null {
  const [look, setLook] = useState<GlassLook | null>(null);
  useEffect(() => {
    if (!onLook) return undefined;
    return followLatest<GlassLook | null>(onLook, getLook, (next) => {
      if (next) setLook(next);
    });
  }, [onLook, getLook]);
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
