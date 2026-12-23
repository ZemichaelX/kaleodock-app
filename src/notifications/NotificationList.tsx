import { useLayoutEffect, useRef } from "react";
import { Icon } from "../design/Icon";
import { firstControl, useFirstFocus } from "./focus";
import { SOURCE_ICON, type Group, type ItemKey, type ListView, type Source } from "./types";
import "./notifications.css";

// The bell's list (Figma "Notification list" 463:27651): Windows'
// notifications, read when the list opens and only with the user's
// notification access on, beside Kaleo's own. Four states: Default, Do
// not disturb, Empty and Access off.

/** What the list's controls ask of the core. */
export interface ListActions {
  /** The Do not disturb switch. Missing where it can't be switched. */
  setQuiet?: ((on: boolean) => void) | undefined;
  /** Dismisses one notification. */
  dismiss: (key: ItemKey) => void;
  /** Dismisses a group: an app's, or one of Kaleo's sources'. */
  dismissGroup: (group: { app: string; source: Source | null }) => void;
  clearAll: () => void;
  /** Opens Windows' notification settings. */
  openSettings: () => void;
  /** Opens Windows' page with the notification access switch. */
  openAccess: () => void;
}

/** A group's name in the list: Kaleo's source, or the Windows app. */
function groupKey(group: Pick<Group, "app" | "source">): string {
  return `${group.source ?? "windows"}.${group.app}`;
}

function GroupCard({ group, actions }: { group: Group; actions: ListActions }) {
  const count = group.items.length;
  return (
    <section className="note-group" aria-label={`${group.app}, ${String(count)}`}>
      <header className="note-group-head">
        {group.source ? (
          <Icon name={SOURCE_ICON[group.source]} size={16} />
        ) : (
          // Windows gives no picture with a notification read this way:
          // the app's initial stands in.
          <span className="note-app" aria-hidden="true">
            {Array.from(group.app)[0]?.toUpperCase() ?? ""}
          </span>
        )}
        <span className="note-app-name">{group.app}</span>
        {count > 1 ? <span className="note-count">{count}</span> : null}
        <button
          type="button"
          className="note-close"
          aria-label={`Dismiss ${group.app}`}
          onClick={() => {
            actions.dismissGroup({ app: group.app, source: group.source });
          }}
        >
          <Icon name="close" size={16} />
        </button>
      </header>
      <ul className="note-items">
        {group.items.map((item) => (
          <li key={`${item.key.from}.${String(item.key.id)}`} className="note-item">
            <span className="note-words">
              <span className="note-title">{item.title}</span>
              {item.body ? <span className="note-body">{item.body}</span> : null}
            </span>
            <span className="note-age">{item.age}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

export function NotificationList({
  view,
  actions: asked,
  inPanel = false,
  takeFocus = false,
}: {
  view: ListView;
  actions: ListActions;
  /** Drawn inside the tray's panel, which is the dialog: the list is then a group in it. */
  inPanel?: boolean;
  /** Opened from the keyboard and on screen: the first control takes the focus. */
  takeFocus?: boolean;
}) {
  const { setQuiet } = asked;
  const empty = view.groups.length === 0;
  const root = useRef<HTMLDivElement>(null);
  // The list is drawn only once there is something to draw: it is there.
  useFirstFocus(root, takeFocus, true);

  // A dismissed group takes its X with it, and the X had the focus. It
  // goes to the X of the group that takes its place (the next one, or the
  // one before if it was the last), or to the first control when no
  // group is left: never to the page, where the keyboard is lost.
  const left = useRef<{ key: string | null; at: number } | null>(null);
  const keys = view.groups.map(groupKey);
  const named = keys.join("\n");
  useLayoutEffect(() => {
    const gone = left.current;
    const card = root.current;
    if (!gone || !card) return;
    // Still listed: Windows has not answered yet.
    if (gone.key === null ? named !== "" : named.split("\n").includes(gone.key)) return;
    left.current = null;
    const closes = card.querySelectorAll<HTMLElement>(".note-close");
    const next = closes[Math.min(gone.at, closes.length - 1)] ?? firstControl(card) ?? card;
    next.focus();
  }, [named]);
  const actions: ListActions = {
    ...asked,
    dismissGroup: (group) => {
      const key = groupKey(group);
      left.current = { key, at: Math.max(0, keys.indexOf(key)) };
      asked.dismissGroup(group);
    },
    clearAll: () => {
      left.current = { key: null, at: 0 };
      asked.clearAll();
    },
  };
  return (
    <div
      ref={root}
      className="note-list kd-glass"
      role={inPanel ? "group" : "dialog"}
      aria-label="Notifications"
      // Never a tab stop; only where the focus rests when nothing else can take it.
      tabIndex={-1}
    >
      <div className="note-head">
        <h2 className="note-heading">Notifications</h2>
        <span className="note-quiet-label" id="note-quiet">
          Do not disturb
        </span>
        <button
          type="button"
          className="note-switch"
          role="switch"
          aria-checked={view.quiet}
          aria-labelledby="note-quiet"
          disabled={!setQuiet}
          onClick={
            setQuiet
              ? () => {
                  setQuiet(!view.quiet);
                }
              : undefined
          }
        >
          <span className="note-switch-knob" />
        </button>
      </div>
      {view.quiet ? (
        <p className="note-banner">
          <Icon name="bell-off" size={16} />
          <span>Quiet for now. New ones wait here without a toast.</span>
        </p>
      ) : null}
      {view.access === "denied" ? (
        // Access is the user's switch in Windows. Kaleo never changes it:
        // it says so in one line and opens the page.
        <div className="note-access">
          {empty ? <Icon name="bell" size={16} /> : null}
          <p className="note-line">Windows notifications show here once access is on.</p>
          <button type="button" className="note-action" onClick={actions.openAccess}>
            <Icon name="external-link" size={16} />
            Open notification settings
          </button>
        </div>
      ) : null}
      {empty ? null : (
        // Only the groups scroll, newest first: the heading and the
        // switch above and the two actions below stay in place.
        <div className="note-groups">
          {view.groups.map((group) => (
            <GroupCard key={groupKey(group)} group={group} actions={actions} />
          ))}
        </div>
      )}
      {empty && view.access === "allowed" ? (
        <div className="note-empty">
          <Icon name="bell" size={16} />
          <p className="note-title">All caught up</p>
          <p className="note-line">New notifications land here.</p>
        </div>
      ) : null}
      {empty ? null : (
        <div className="note-foot">
          <button type="button" className="note-link" onClick={actions.openSettings}>
            Notification settings
          </button>
          <button type="button" className="note-clear" onClick={actions.clearAll}>
            Clear all
          </button>
        </div>
      )}
    </div>
  );
}
