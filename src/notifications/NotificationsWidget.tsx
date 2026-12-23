import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import { localesOf, shortTimeFormatter } from "../tray/clock";
import type { Day } from "../widgets/calendar";
import { AppIcon } from "../widgets/local/AppIcon";
import type { LocalCore } from "../widgets/local/core";
import { Glyph } from "../widgets/local/Glyph";
import { Chip, Head, TextButton } from "../widgets/local/parts";
import { useToday } from "../widgets/useToday";
import { SOURCE_ICON } from "./types";
import type { ItemKey, WidgetRow, WidgetView } from "./types";
import "./widget.css";

// The Notifications widget (Figma "Notifications" 332:37556): the
// notifications that wait, in one calm list. S is the count and which
// apps, M the latest two, L the latest four with Clear all; the dock tile
// is the count. With notification access off, each says so, with a button
// to Windows' own page.
//
// It is not a live mirror. Windows is read when a face comes into sight
// (it is made, or its page is shown again after being covered) and after
// Clear all: never on a timer, never as notifications arrive. Kaleo's own
// show at once, since they are ours.

/** What the widget asks of the core. */
export interface NotificationsWidgetCore {
  /**
   * The view. With `fresh`, Windows is read now; without, the view is
   * what the last read found, with Kaleo's own as they are now.
   */
  read: (fresh: boolean) => Promise<WidgetView | null>;
  /**
   * What the widget shows may have changed without a read of its own: one
   * of Kaleo's came or went, Do Not Disturb switched, or another face
   * read Windows. Returns how to stop listening.
   */
  onChanged?: (listener: () => void) => () => void;
  /** Clears these: Kaleo's own, and Windows' from Windows' own list too. */
  clear: (keys: ItemKey[]) => Promise<void> | void;
  /** Windows' own page for notification access. Kaleo never flips the switch. */
  openAccess: () => void;
  /** The apps' icons, read by id. */
  apps?: LocalCore["apps"];
}

export type Clock = Pick<CalendarView, "locale" | "hour12">;

interface NotificationsWidgetProps {
  size: WidgetSize;
  calendar: Clock;
  core: NotificationsWidgetCore;
  /** For tests and the design shots: a fixed view and a fixed today. */
  view?: WidgetView;
  today?: Day;
}

/** How many lines each size lists. */
const LISTED: Record<WidgetSize, number> = { S: 0, M: 2, L: 4 };
/** S shows this many apps' icons. */
const FACES = 3;
/** M names this many apps among those it does not list. */
const NAMED = 3;

/**
 * The view, read by the rule above. `clear` clears what the view held
 * when it was pressed, then reads Windows again.
 */
export function useNotifications(
  core: NotificationsWidgetCore,
  fixed?: WidgetView,
): { view: WidgetView | null; clear: () => void } {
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
    // added, the dock tile's flyout opened).
    if (document.visibilityState === "visible") ask(true);
    // In sight again: the desktop was uncovered.
    const seen = () => {
      if (document.visibilityState === "visible") ask(true);
    };
    document.addEventListener("visibilitychange", seen);
    const stop = core.onChanged?.(() => {
      ask(false);
    });
    return () => {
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

  return { view, clear };
}

/** "21:24" for one of today's, "12 Dec" for an older one, the user's way. */
export function timeWords(calendar: Clock): (atMs: number, today: Day) => string {
  const time = shortTimeFormatter({ locale: calendar.locale, hour12: calendar.hour12, seconds: false });
  const day = new Intl.DateTimeFormat(localesOf(calendar.locale), { day: "numeric", month: "short" });
  return (atMs, today) => {
    const at = new Date(atMs);
    const same = at.getFullYear() === today.year && at.getMonth() === today.month && at.getDate() === today.date;
    return same ? time(at) : day.format(at);
  };
}

/** The apps of `rows`, each once, in the rows' order. */
function appsOf(rows: readonly WidgetRow[]): WidgetRow[] {
  const seen = new Set<string>();
  return rows.filter((row) => {
    const key = row.source ?? `app:${row.appId || row.app}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

/** "Steam", "Steam and Chrome", "Steam, Chrome and Notion", "Steam, Chrome and 2 other apps". */
export function namesText(names: readonly string[]): string {
  const [first, second, third] = names;
  if (first === undefined) return "";
  if (second === undefined) return first;
  if (third === undefined) return `${first} and ${second}`;
  if (names.length === NAMED) return `${first}, ${second} and ${third}`;
  return `${first}, ${second} and ${String(names.length - 2)} other apps`;
}

/** "5 more from Steam, Chrome and Notion": what M does not list. */
export function moreText(rest: readonly WidgetRow[]): string {
  return `${String(rest.length)} more from ${namesText(appsOf(rest).map((row) => row.app))}`;
}

/** Whose notification it is: the app's own icon, one of Kaleo's, or the name's first letter. */
function Face({ core, row, px }: { core: NotificationsWidgetCore; row: WidgetRow; px: 22 | 24 }) {
  if (row.source !== null) {
    return (
      <span className="nw-face" style={{ width: px, height: px }} aria-hidden="true">
        <Icon name={SOURCE_ICON[row.source]} size={16} />
      </span>
    );
  }
  // An app without an id has no icon to read: its letter stands.
  const apps = row.appId ? core.apps : undefined;
  return <AppIcon core={apps ? { apps } : {}} app={{ id: row.appId, name: row.app }} px={px} />;
}

function Rows({
  core,
  rows,
  calendar,
  today,
}: {
  core: NotificationsWidgetCore;
  rows: readonly WidgetRow[];
  calendar: Clock;
  today: Day;
}) {
  const words = useMemo(() => timeWords(calendar), [calendar]);
  return (
    <ul className="nw-rows">
      {rows.map((row) => (
        <li key={`${row.key.from}:${String(row.key.id)}`} className="nw-row">
          <Face core={core} row={row} px={24} />
          <span className="nw-words">
            <span className="nw-top">
              <span className="kd-w-label nw-title">{row.title || row.app}</span>
              <span className="kd-w-caption kl-digits nw-time">{words(row.atMs, today)}</span>
            </span>
            <span className="kd-w-caption nw-text">{row.body || row.app}</span>
          </span>
        </li>
      ))}
    </ul>
  );
}

/** Notification access is off: one line and the way to Windows' own page. */
function AccessOff({ size, core }: { size: WidgetSize; core: NotificationsWidgetCore }) {
  const say = <span className="kd-w-body kl-quiet kl-say">Windows notifications show here once access is on.</span>;
  return (
    <div className="kl nw" data-size={size} data-state="access-off">
      <Head icon="bell" title="Notifications" />
      {size === "L" ? (
        <span className="kl-body nw-off">
          <span className="nw-off-well" aria-hidden="true">
            <Glyph name="bell" size={20} />
          </span>
          {say}
        </span>
      ) : (
        <span className="kl-body">{say}</span>
      )}
      <span className="kl-foot nw-keep">
        {size === "S" ? (
          // S has no room for the icon beside its two words (1087:54145).
          <TextButton primary wide label="Open notification settings" onClick={core.openAccess}>
            Open settings
          </TextButton>
        ) : (
          <TextButton icon="external-link" primary onClick={core.openAccess}>
            Open notification settings
          </TextButton>
        )}
      </span>
    </div>
  );
}

export function NotificationsWidget({ size, calendar, core, view: fixed, today: fixedToday }: NotificationsWidgetProps) {
  const { view, clear } = useNotifications(core, fixed);
  const today = useToday(fixedToday);
  const quietWords = useMemo(() => timeWords(calendar), [calendar]);

  // Before the first read there is nothing to say yet: the head alone.
  if (view === null) {
    return (
      <div className="kl nw" data-size={size}>
        <Head icon="bell" title="Notifications" />
      </div>
    );
  }
  if (view.access === "denied") return <AccessOff size={size} core={core} />;

  const count = view.rows.length;

  if (size === "S") {
    return (
      <div className="kl nw" data-size="S">
        <Head icon="bell" title="Notifications" />
        <span className="kl-time" role="status">
          <span className="kd-w-display-l kl-digits">{count}</span>
          <span className="kd-w-title kl-quiet">new</span>
        </span>
        {count > 0 ? (
          <span className="kl-foot nw-faces">
            {appsOf(view.rows)
              .slice(0, FACES)
              .map((row) => (
                <Face key={`${row.key.from}:${String(row.key.id)}`} core={core} row={row} px={22} />
              ))}
          </span>
        ) : null}
      </div>
    );
  }

  if (count === 0) {
    return (
      <div className="kl nw" data-size={size}>
        <Head icon="bell" title="Notifications" />
        <span className="kl-body">
          <span className="kd-w-body kl-quiet kl-say">No new notifications.</span>
          {size === "L" && view.quiet ? <Quiet until={view.quietUntilMs} words={quietWords} today={today} /> : null}
        </span>
      </div>
    );
  }

  const listed = view.rows.slice(0, LISTED[size]);
  const rest = view.rows.slice(LISTED[size]);
  const head = (
    <Head icon="bell" title="Notifications">
      <Chip accent plain>{`${String(count)} new`}</Chip>
    </Head>
  );

  if (size === "M") {
    return (
      <div className="kl nw" data-size="M">
        {head}
        <span className="kl-body">
          <Rows core={core} rows={listed} calendar={calendar} today={today} />
        </span>
        {rest.length > 0 ? <span className="kd-w-caption kl-cut nw-keep">{moreText(rest)}</span> : null}
      </div>
    );
  }

  return (
    <div className="kl nw" data-size="L">
      {head}
      <span className="kl-body">
        <Rows core={core} rows={listed} calendar={calendar} today={today} />
        {view.quiet ? <Quiet until={view.quietUntilMs} words={quietWords} today={today} /> : null}
      </span>
      <span className="nw-foot">
        <span className="kd-w-caption kl-cut">
          {rest.length > 0 ? `${String(rest.length)} more from earlier` : ""}
        </span>
        <TextButton label="Clear all notifications, in Windows too" onClick={clear}>
          Clear all
        </TextButton>
      </span>
    </div>
  );
}

/** "Do Not Disturb holds alerts until 22:00", or without a time when it has no end of its own. */
function Quiet({
  until,
  words,
  today,
}: {
  until: number | null;
  words: (atMs: number, today: Day) => string;
  today: Day;
}) {
  return (
    <span className="kl-note kd-w-caption nw-quiet">
      <Glyph name="bell-off" size={16} />
      <span className="kl-cut">
        {until === null ? "Do Not Disturb holds alerts" : `Do Not Disturb holds alerts until ${words(until, today)}`}
      </span>
    </span>
  );
}

/**
 * The dock tile's inside (332:37030): the bell, the count and "new". The
 * dock draws the pill, its menu and its press; the words use the dock
 * sheet's own styles.
 */
export function NotificationsDockTile({ core, view: fixed }: { core: NotificationsWidgetCore; view?: WidgetView }) {
  const { view } = useNotifications(core, fixed);
  const off = view?.access === "denied";
  return (
    <>
      <Icon name="bell" size={20} />
      {view === null ? null : off ? (
        <span className="dock-w-label">Access off</span>
      ) : (
        <>
          {/* The count is in the label's size here (332:37033), not the dock's large figure. */}
          <span className="dock-w-track">{view.rows.length}</span>
          <span className="dock-w-label">new</span>
        </>
      )}
    </>
  );
}
