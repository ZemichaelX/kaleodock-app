import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { whenAtRest } from "../control/gliding";
import { Icon } from "../design/Icon";
import { Switch } from "../design/Switch";
import { useFirstFocus, useFocusAfterRemoval } from "./focus";
import { useHalfRow } from "./halfRow";
import type { LastSize } from "./lastSize";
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

/** How many quiet rows wait: more than any screen's room, the rest is cut. */
const WAITING_GROUPS = 12;

/** Where the notifications will be, until Windows has answered: shapes of rows, no words. */
function WaitingRows({ ref }: { ref: RefObject<HTMLDivElement | null> }) {
  return (
    <div ref={ref} className="note-waiting" aria-hidden="true">
      {Array.from({ length: WAITING_GROUPS }, (_, at) => (
        <div key={at} className="note-group">
          <div className="note-group-head">
            <i className="note-ghost" data-ghost="app" />
            <i className="note-ghost" data-ghost="name" />
          </div>
          <div className="note-item">
            <span className="note-words">
              <i className="note-ghost" data-ghost="title" />
              <i className="note-ghost" data-ghost="body" />
            </span>
          </div>
        </div>
      ))}
    </div>
  );
}

/** How long the quiet rows stay once what they stood for comes over them: its fade, and a frame. */
export const COMING_MS = 200;

/**
 * How the list's first answer takes the quiet rows' place (KD-640). It is
 * laid out over them first, all but clear (`under`), while they stay as they
 * are: a long list takes a moment to be painted, and taken away with the
 * answer they left an empty panel for that long. Once it is painted the two
 * change over in one step (`over`), and then the quiet rows are gone (null).
 * Give the ref to the quiet rows: they stay where they stood meanwhile.
 */
function useComing(list: RefObject<HTMLElement | null>, waits: boolean) {
  const [stage, setStage] = useState<"waits" | "under" | "over" | null>(waits ? "waits" : null);
  if (stage === "waits" && !waits) setStage("under");
  const rows = useRef<HTMLDivElement>(null);
  const stood = useRef({ top: 0, bottom: 0 });
  useLayoutEffect(() => {
    const [card, element] = [list.current, rows.current];
    if (!card || !element) return;
    if (waits) {
      const top = element.offsetTop;
      stood.current = { top, bottom: card.clientHeight - top - element.offsetHeight };
      return;
    }
    // Out of the layout, which is the answer's own now; never over the foot.
    const foot = card.querySelector<HTMLElement>(".note-foot");
    const above = foot ? card.clientHeight - foot.offsetTop + 12 : 0;
    element.style.top = `${String(stood.current.top)}px`;
    element.style.bottom = `${String(Math.max(stood.current.bottom, above))}px`;
  }, [list, waits]);
  useEffect(() => {
    if (stage === "over") {
      const timer = window.setTimeout(() => {
        setStage(null);
      }, COMING_MS);
      return () => {
        window.clearTimeout(timer);
      };
    }
    if (stage !== "under") return undefined;
    // The first frame paints it, the second comes after that.
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => {
        setStage("over");
      });
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [stage]);
  return { rows, there: stage !== null, coming: stage === "waits" ? null : stage };
}

export function NotificationList({
  view,
  waiting,
  unanswered = waiting !== undefined,
  onDrawn,
  actions: asked,
  inPanel = false,
  takeFocus = false,
}: {
  view: ListView;
  /** The list's first answer is still on the way: it stands at this size, with quiet rows for what comes. */
  waiting?: LastSize | undefined;
  /** The answer is still on the way, also with the list of the last time on the screen meanwhile. */
  unanswered?: boolean;
  /** Hears the size the list has come to rest at with what it holds. */
  onDrawn?: ((size: LastSize) => void) | undefined;
  actions: ListActions;
  /** Drawn inside the tray's panel, which is the dialog: the list is then a group in it. */
  inPanel?: boolean;
  /** Opened from the keyboard and on screen: the first control takes the focus. */
  takeFocus?: boolean;
}) {
  const { setQuiet } = asked;
  const empty = view.groups.length === 0;
  const count = view.groups.reduce((all, group) => all + group.items.length, 0);
  const waits = waiting !== undefined;
  const root = useRef<HTMLDivElement>(null);
  // What comes after a wait comes in softly; a list drawn whole is just there.
  const { rows, there, coming } = useComing(root, waits);
  const groups = useRef<HTMLDivElement>(null);
  // With more than fits, half of the next row shows where the list is cut.
  useHalfRow(groups, ".note-group-head, .note-item", !empty);
  // The heading and the switch are there from the first frame.
  useFirstFocus(root, takeFocus, true);
  useEffect(() => {
    const element = root.current;
    if (!element || waits || !onDrawn) return undefined;
    let callOff: (() => void) | undefined;
    const keep = () => {
      callOff?.();
      callOff = whenAtRest(element, () => {
        // Its laid-out height, without the rise and scale the panel opens with.
        const height = element.offsetHeight;
        if (height > 0) onDrawn({ height, count });
      });
    };
    keep();
    const observer = new ResizeObserver(keep);
    observer.observe(element);
    return () => {
      callOff?.();
      observer.disconnect();
    };
  }, [waits, onDrawn, count]);

  // A dismissed group takes its X with it, and the X had the focus. It
  // goes to the X of the group that takes its place, or to the first
  // control when no group is left: never to the page.
  const taken = useFocusAfterRemoval(root, view.groups.map(groupKey), ".note-close");
  const actions: ListActions = {
    ...asked,
    dismissGroup: (group) => {
      taken(groupKey(group));
      asked.dismissGroup(group);
    },
    clearAll: () => {
      taken(null);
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
      aria-busy={unanswered || undefined}
      data-coming={coming ?? undefined}
      style={waiting ? { height: `${String(waiting.height)}px` } : undefined}
    >
      <div className="note-head">
        <h2 className="note-heading">Notifications</h2>
        <span className="note-quiet-label" id="note-quiet">
          Do not disturb
        </span>
        <Switch
          on={view.quiet}
          labelledby="note-quiet"
          disabled={!setQuiet}
          onChange={(quiet) => {
            setQuiet?.(quiet);
          }}
        />
      </div>
      {view.quiet ? (
        <p className="note-banner">
          <Icon name="bell-off" size={16} />
          <span>Quiet for now. New ones wait here and don’t pop up.</span>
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
      {there ? <WaitingRows ref={rows} /> : null}
      {empty ? null : (
        // Only the groups scroll, newest first: the heading and the
        // switch above and the two actions below stay in place.
        <div ref={groups} className="note-groups half-row-list">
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
      {/* Still there from the last time, so it doesn't come and go. */}
      {empty && !(waiting && waiting.count > 0) ? null : (
        <div className="note-foot">
          <button type="button" className="note-link" onClick={actions.openSettings}>
            Notification settings
          </button>
          <button type="button" className="note-clear" disabled={unanswered} onClick={actions.clearAll}>
            Clear all
          </button>
        </div>
      )}
    </div>
  );
}
