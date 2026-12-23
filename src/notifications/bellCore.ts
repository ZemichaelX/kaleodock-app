import { useEffect, useState } from "react";
import type { Bell } from "./types";

// The bell's state for its tile in the tray. In a file of its own: the
// dock draws the tile at start-up and must not load the list with it
// (BellPanel.tsx), which only the popups' window shows.

/** What the tray's bell tile asks of the core. */
export interface BellCore {
  read: () => Promise<Bell | null>;
  listen: (hear: (bell: Bell) => void) => Promise<() => void>;
}

/** The bell's state, for its tile: read once and then heard. */
export function useBell(core: BellCore, fixed?: Bell): Bell {
  const [bell, setBell] = useState<Bell>("none");
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    let gone = false;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .listen((next) => {
        heard = true;
        if (!gone) setBell(next);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    // What was heard meanwhile is newer than this answer.
    void core.read().then((first) => {
      if (first !== null && !gone && !heard) setBell(first);
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [core, fixed]);
  return fixed ?? bell;
}
