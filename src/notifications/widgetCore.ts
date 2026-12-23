import { useCallback, useEffect, useRef, useState } from "react";
import type { LocalCore } from "../widgets/local/core";
import type { ItemKey, WidgetView } from "./types";

// What the Notifications widget and its dock tile ask of the core, and
// when they ask. It is not a live mirror: Windows is read when a face
// comes into sight (it is made, or its page is shown again after being
// covered), when the dock's tile is pressed and after Clear all, never on
// a timer and never as notifications arrive. Kaleo's own show at once,
// since they are ours.
//
// Nothing here imports the widget's faces: the dock loads the tile only.

/** What the widget asks of the core. */
export interface NotificationsCore {
  /**
   * The view. With `fresh`, Windows is read now; without, the view is
   * what the last read found, with Kaleo's own as they are now.
   */
  read: (fresh: boolean) => Promise<WidgetView | null>;
  /**
   * Hears when what the widget shows may have changed without a read of
   * its own: one of Kaleo's came or went, Do Not Disturb switched, or
   * another face read Windows. Gives back how to stop hearing.
   */
  listen?: (hear: () => void) => Promise<() => void>;
  /** Clears these: Kaleo's own, and Windows' from Windows' own list too. */
  clear: (keys: ItemKey[]) => Promise<void> | void;
  /** Windows' own page for notification access. Kaleo never flips the switch. */
  openAccess: () => void;
  /** The apps' icons, read by id. */
  apps?: LocalCore["apps"];
}

/** For a page without them: only the head is drawn. */
export const UNREAD: NotificationsCore = {
  read: () => Promise.resolve(null),
  clear: () => undefined,
  openAccess: () => undefined,
};

/**
 * The view, read by the rule above. `clear` clears what the view held
 * when it was pressed, then reads Windows again; `again` only reads it.
 */
export function useNotifications(
  core: NotificationsCore,
  fixed?: WidgetView,
): { view: WidgetView | null; clear: () => void; again: () => void } {
  const [read, setRead] = useState<WidgetView | null>(null);
  const asked = useRef(0);
  const view = fixed ?? read;

  const ask = useCallback(
    (fresh: boolean) => {
      const mine = ++asked.current;
      void core.read(fresh).then((next) => {
        // An answer that a later ask overtook is dropped.
        if (next !== null && mine === asked.current) setRead(next);
      });
    },
    [core],
  );

  useEffect(() => {
    if (fixed) return undefined;
    // In sight now: the widget was made (Kaleo started, the widget was
    // added).
    if (document.visibilityState === "visible") ask(true);
    // In sight again: the desktop was uncovered.
    const seen = () => {
      if (document.visibilityState === "visible") ask(true);
    };
    document.addEventListener("visibilitychange", seen);
    let gone = false;
    let stop: (() => void) | undefined;
    void core
      .listen?.(() => {
        ask(false);
      })
      .then((unlisten) => {
        if (gone) unlisten();
        else stop = unlisten;
      });
    return () => {
      gone = true;
      // Nothing that is still on its way is shown.
      asked.current += 1;
      document.removeEventListener("visibilitychange", seen);
      stop?.();
    };
  }, [ask, core, fixed]);

  const clear = useCallback(() => {
    // Only what was on the widget at the press: nothing that came to
    // Windows since is cleared unseen.
    const keys = (view?.rows ?? []).map((row) => row.key);
    if (keys.length === 0) return;
    void Promise.resolve(core.clear(keys)).then(() => {
      ask(true);
    });
  }, [ask, core, view]);

  const again = useCallback(() => {
    ask(true);
  }, [ask]);

  return { view, clear, again };
}
