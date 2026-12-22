import { useEffect, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import { SOURCE_ICON, SOURCE_NAME, type Note } from "./types";
import "./notifications.css";

// Kaleo's own toast, from the dock's end (Figma "Toast" 463:27394,
// Kind=Kaleo: Default 1084:138067, Hover 1084:138093): a timer that
// ended, a Focus round, the File shelf, a Smart moment. Other apps'
// toasts stay Windows' own until the signed release.
//
// It shows for `ms`, with a line that runs out. The pointer on it keeps it
// open ("Kept open") and shows a close button; when the pointer leaves,
// its time starts over.

export interface ToastActions {
  /** One of the toast's buttons was pressed: its id goes back to what posted it. */
  act: (noteId: number, actionId: string) => void;
  /** Dismiss: the notification goes, from the list too. */
  dismiss: (noteId: number) => void;
  /** Its time ran out: the toast goes, the notification stays in the list. */
  done: (noteId: number) => void;
}

/** How long a toast shows (crates/core/src/notifications.rs, TOAST_MS). */
export const TOAST_MS = 6000;

export function Toast({
  note,
  actions,
  ms = TOAST_MS,
}: {
  note: Note;
  actions: ToastActions;
  ms?: number;
}) {
  const [kept, setKept] = useState(false);
  const { done } = actions;
  const told = useRef(done);
  useEffect(() => {
    told.current = done;
  }, [done]);
  // Its time: from when it shows, and again from when the pointer leaves.
  useEffect(() => {
    if (kept) return undefined;
    const timer = window.setTimeout(() => {
      told.current(note.id);
    }, ms);
    return () => {
      window.clearTimeout(timer);
    };
  }, [kept, note.id, ms]);
  return (
    <div
      className="note-toast kd-glass"
      role="status"
      aria-live="polite"
      data-kept={kept}
      onPointerEnter={() => {
        setKept(true);
      }}
      onPointerLeave={() => {
        setKept(false);
      }}
    >
      <div className="note-toast-top">
        <span className="note-toast-icon">
          <Icon name={SOURCE_ICON[note.source]} size={16} />
        </span>
        <div className="note-toast-words">
          <div className="note-toast-meta">
            <span className="note-age">{SOURCE_NAME[note.source]}</span>
            <span className="note-age">{kept ? "Kept open" : "now"}</span>
          </div>
          <p className="note-title">{note.title}</p>
          {note.body ? <p className="note-body">{note.body}</p> : null}
        </div>
        {kept ? (
          <button
            type="button"
            className="note-toast-close"
            aria-label="Close"
            onClick={() => {
              actions.done(note.id);
            }}
          >
            <Icon name="close" size={16} />
          </button>
        ) : null}
      </div>
      {note.actions.length > 0 ? (
        <div className="note-toast-actions">
          {note.actions.map((action) => (
            <button
              key={action.id}
              type="button"
              className="note-toast-button"
              onClick={() => {
                if (action.id === "dismiss") actions.dismiss(note.id);
                else actions.act(note.id, action.id);
              }}
            >
              {action.label}
            </button>
          ))}
        </div>
      ) : null}
      {kept ? null : (
        // Restarts with the note (the key), and runs for the toast's time.
        <div className="note-toast-time" aria-hidden="true">
          <i key={note.id} style={{ animationDuration: `${String(ms)}ms` }} />
        </div>
      )}
    </div>
  );
}
