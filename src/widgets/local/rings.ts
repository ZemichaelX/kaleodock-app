import { useEffect } from "react";
import type { LocalCore, Ring } from "./core";

/**
 * Keeps the core told of the rings widget `id` has coming. Only the widget
 * on the desktop does (every widget has one), not its tile in the dock.
 */
export function useRings(id: number, rings: readonly Ring[], setRings: LocalCore["setRings"] | undefined): void {
  const told = JSON.stringify(rings);
  useEffect(() => {
    if (setRings) void setRings(id, JSON.parse(told) as Ring[]);
  }, [id, told, setRings]);
  // A widget that is taken off the desktop rings no more. A page that is
  // let go doesn't get here, so its rings stay.
  useEffect(() => {
    if (!setRings) return undefined;
    return () => {
      void setRings(id, []);
    };
  }, [id, setRings]);
}
