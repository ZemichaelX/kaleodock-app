import { useCallback, useEffect, useRef, useState } from "react";
import { NotificationList } from "./NotificationList";
import type { ListActions } from "./NotificationList";
import type { ItemKey, Listed, ListView } from "./types";

export { useBell, type BellCore } from "./bellCore";

// The bell's list in its panel, and the bell's state for its tile, with
// the rule for when Windows is read (docs/notifications.md, the owner's
// decision of 17 December): when the list opens, and after the user's own
// actions in it (a close, Clear all), only with notification access on.
// One of Kaleo's own that arrives while the list is open is added without
// a new read of Windows. Never on a timer. Closing the list tells the
// core, which then drops what Windows held.

/** What the list asks of the core. */
export interface NotificationsListCore {
  /**
   * The list. With `fresh`, Windows is read now; without, it is what the
   * last read found, with Kaleo's own as they are now.
   */
  read: (fresh: boolean) => Promise<Listed | null>;
  /** Hears when the bell changes (one of Kaleo's came or went, Do Not Disturb switched). */
  listen?: (hear: () => void) => Promise<() => void>;
  /** Dismisses these: Kaleo's own, and Windows' from Windows' own list too. */
  dismiss: (keys: ItemKey[]) => Promise<void> | void;
  /** Clear all, Windows' too, as Windows' own notification centre does. */
  clearAll: () => Promise<void> | void;
  /** The list was closed. */
  closed: () => void;
  /** The Do not disturb switch; missing where it can't be switched. */
  setQuiet?: (on: boolean) => void;
  /** Windows' notification settings. */
  openSettings: () => void;
  /** Windows' own page for notification access. Kaleo never flips the switch. */
  openAccess: () => void;
}

/**
 * The list in the bell's panel. It is made when the panel opens and taken
 * away when it closes: that is how it knows.
 */
/**
 * The longest the list waits for Windows before it shows: a press on the
 * bell must never look dead. Past it the list shows Kaleo's own and fills
 * in once, when Windows answers.
 */
export const LIST_WITHIN_MS = 300;

export function BellPanel({
  core,
  view: fixed,
  inPanel = false,
  takeFocus = false,
}: {
  core: NotificationsListCore;
  view?: ListView;
  /** Drawn inside the tray's panel (the popups' window), which is the dialog. */
  inPanel?: boolean;
  /** Opened from the keyboard and on screen: the list's first control takes the focus when it is there. */
  takeFocus?: boolean;
}) {
  const [read, setRead] = useState<ListView | null>(null);
  // Which opening this is. An answer to an ask made before the list
  // closed belongs to no list any more.
  const opening = useRef(0);
  const open = useRef(false);
  // The count of the answer shown (`Listed.made`).
  const shown = useRef(0);
  const view = fixed ?? read;

  const ask = useCallback(
    (fresh: boolean) => {
      // Nothing is asked for a list that has closed: a read of Windows
      // begun then would have nobody to show it to.
      if (!open.current) return;
      const mine = opening.current;
      void core.read(fresh).then((next) => {
        if (next === null || mine !== opening.current) return;
        // The app counts its answers as it makes them. One made before
        // the one shown is late, whenever it was asked for: the first
        // read's answer comes after the quick ones asked while Windows
        // was still answering, and it is the newer.
        if (next.made <= shown.current) return;
        shown.current = next.made;
        setRead(next);
      });
    },
    [core],
  );

  useEffect(() => {
    if (fixed) return undefined;
    open.current = true;
    shown.current = 0;
    // The list opened: the one moment Windows is read unasked.
    ask(true);
    // Windows usually answers well inside this, and the list then shows
    // whole. If it has not, the list shows with Kaleo's own (the core
    // reads nothing for this ask) and grows once when the answer comes.
    const slow = window.setTimeout(() => {
      if (shown.current === 0) ask(false);
    }, LIST_WITHIN_MS);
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
      window.clearTimeout(slow);
      gone = true;
      open.current = false;
      opening.current += 1;
      stop?.();
      core.closed();
    };
  }, [ask, core, fixed]);

  // After the user's own action Windows is read again, so the list shows
  // what is left there.
  const then = useCallback(
    (work: Promise<void> | void) => {
      void Promise.resolve(work).then(() => {
        ask(true);
      });
    },
    [ask],
  );

  if (view === null) return null;

  const actions: ListActions = {
    setQuiet: core.setQuiet,
    dismiss: (key) => {
      then(core.dismiss([key]));
    },
    dismissGroup: ({ app, source }) => {
      const group = view.groups.find((one) => one.app === app && one.source === source);
      if (group) then(core.dismiss(group.items.map((item) => item.key)));
    },
    clearAll: () => {
      then(core.clearAll());
    },
    openSettings: core.openSettings,
    openAccess: core.openAccess,
  };
  return <NotificationList view={view} actions={actions} inPanel={inPanel} takeFocus={takeFocus} />;
}

// For the popups' window, which loads the list only when the bell opens it.
export default BellPanel;
