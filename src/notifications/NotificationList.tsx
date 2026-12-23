import { Icon } from "../design/Icon";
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
  actions,
  inPanel = false,
}: {
  view: ListView;
  actions: ListActions;
  /** Drawn inside the tray's panel, which is the dialog: the list is then a group in it. */
  inPanel?: boolean;
}) {
  const { setQuiet } = actions;
  const empty = view.groups.length === 0;
  return (
    <div className="note-list kd-glass" role={inPanel ? "group" : "dialog"} aria-label="Notifications">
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
      {view.groups.map((group) => (
        <GroupCard
          key={`${group.source ?? "windows"}.${group.app}`}
          group={group}
          actions={actions}
        />
      ))}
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
