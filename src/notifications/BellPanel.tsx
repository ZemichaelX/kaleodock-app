import { useCallback, useEffect, useRef, useState } from "react";
import { clearedLastList, clearsSoFar, dismissedFromLastList, keepLastList, lastList } from "./lastList";
import { keepLastSize, lastSize, type LastSize } from "./lastSize";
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

/** What the list was last drawn at (lastSize.ts). */
const LAST = "notifications";

/**
 * How tall the list opens before it was ever drawn, in CSS px: a head, a
 * few rows and a foot. The core's own first guess is the same
 * (src-tauri/src/panel.rs, FIRST_NOTIFICATIONS_HEIGHT_DIP).
 */
export const FIRST_HEIGHT = 480;

/**
 * How long the list waits for Windows before it goes on without it. A slow
 * answer takes a second at most; past this Windows isn't answering, and the
 * list shows Kaleo's own instead of rows that never fill in.
 */
export const WITHOUT_WINDOWS_MS = 5000;

/**
 * The list in the bell's panel. It is made when the panel opens and taken
 * away when it closes: that is how it knows.
 *
 * It opens once, at the size it had last, with its heading, the switch and
 * quiet rows where the notifications will be; they come in where they stand
 * when Windows has answered (KD-416). Never Kaleo's own first and Windows'
 * after. From the second opening on the list of the last time stands there
 * instead of the quiet rows, and the answer takes its place row by row
 * (KD-640, lastList.ts).
 */
export function BellPanel({
  core,
  view: fixed,
  quiet = false,
  inPanel = false,
  takeFocus = false,
}: {
  core: NotificationsListCore;
  view?: ListView;
  /** Do Not Disturb is on, as the tray has it: the list's switch before its first answer. */
  quiet?: boolean;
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
  // Whether an answer without Windows' part may be shown.
  const without = useRef(false);
  // Read once, as the list opens.
  const [last] = useState(() => lastSize(LAST));
  const [before] = useState(() => (fixed ? null : lastList()));
  // The list of the last time is no answer: `read` and `shown` don't know
  // of it, so the waits go on as without it. The switch is the tray's.
  const view = fixed ?? read ?? (before && { access: "allowed", quiet, groups: before });

  const ask = useCallback(
    (fresh: boolean) => {
      // Nothing is asked for a list that has closed: a read of Windows
      // begun then would have nobody to show it to.
      if (!open.current) return;
      const mine = opening.current;
      const asked = clearsSoFar();
      void core.read(fresh).then((next) => {
        if (next === null || mine !== opening.current) return;
        // The app counts its answers as it makes them. One made before
        // the one shown is late, whenever it was asked for: the first
        // read's answer comes after the quick ones asked while Windows
        // was still answering, and it is the newer.
        if (next.made <= shown.current) return;
        // Windows hasn't answered yet: Kaleo's own come with the rest.
        if (next.access === null && !without.current) return;
        shown.current = next.made;
        keepLastList(next, asked);
        setRead(next);
      });
    },
    [core],
  );

  useEffect(() => {
    if (fixed) return undefined;
    open.current = true;
    shown.current = 0;
    without.current = false;
    // The list opened: the one moment Windows is read unasked.
    ask(true);
    // The core reads nothing for this ask.
    const slow = window.setTimeout(() => {
      without.current = true;
      if (shown.current === 0) ask(false);
    }, WITHOUT_WINDOWS_MS);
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

  const drawn = useCallback((size: LastSize) => {
    keepLastSize(LAST, size);
  }, []);

  // Out of the list of the last time at once, before the core has done it
  // and whether or not this list is still open then.
  const dismiss = (keys: ItemKey[]) => {
    dismissedFromLastList(keys);
    then(core.dismiss(keys));
  };
  const actions: ListActions = {
    setQuiet: core.setQuiet,
    dismiss: (key) => {
      dismiss([key]);
    },
    dismissGroup: ({ app, source }) => {
      const group = view?.groups.find((one) => one.app === app && one.source === source);
      if (group) dismiss(group.items.map((item) => item.key));
    },
    clearAll: () => {
      // Now, and again once it is done: an answer made in between may still
      // hold what was cleared.
      clearedLastList();
      then(Promise.resolve(core.clearAll()).then(clearedLastList));
    },
    openSettings: core.openSettings,
    openAccess: core.openAccess,
  };
  return (
    <NotificationList
      view={view ?? { access: null, quiet, groups: [] }}
      waiting={view === null ? (last ?? { height: FIRST_HEIGHT, count: 1 }) : undefined}
      unanswered={!fixed && read === null}
      onDrawn={fixed ? undefined : drawn}
      actions={actions}
      inPanel={inPanel}
      takeFocus={takeFocus}
    />
  );
}

// For the popups' window, which loads the list only when the bell opens it.
export default BellPanel;
