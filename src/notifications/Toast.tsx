import { useEffect, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import { shortTimeFormatter } from "../tray/clock";
import { SCENE_ICON, SOURCE_ICON, SOURCE_NAME, type Note } from "./types";
import "./notifications.css";

// Kaleo's own toast, from the dock's end (Figma "Toast" 463:27394,
// Kind=Kaleo: Default 1084:138067, Hover 1084:138093): a timer that
// ended, a Focus round, the File shelf, a Smart moment. Other apps'
// toasts stay Windows' own until the signed release.
//
// It shows for `ms`, with a line that runs out. The pointer on it keeps it
// open ("Kept open") and shows a close button; when the pointer leaves,
// its time starts over.
//
// An alarm's toast stays (`note.stays`): no time to run out and no close.
// One that rings has Snooze and Stop until the ring ends, says when the
// alarm was set for, and is announced at once. Alarms that were missed
// (`note.rows`) are listed with their times, with one Dismiss for all.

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

/**
 * How long a toast with two questions shows: at least 12 seconds on the
 * screen, there is twice as much to read and to decide (tester round 1Y).
 * This time starts when the toast is drawn, and its window shows a moment
 * later, so a second is added: measured on Windows from the window shown
 * to hidden, 12 s here was slightly less there.
 */
export const TWO_QUESTIONS_MS = 13_000;

type Clock = Pick<Note, "locale" | "hour12">;

/** "07:30", or "7:30 AM": as the clock tile writes the time (KD-173). */
export function clockOf(atMs: number, { locale, hour12 }: Clock): string {
  return shortTimeFormatter({ locale, hour12, seconds: false })(new Date(atMs));
}

/** A "missed" toast lists at most this many alarms, then says how many more. */
const LISTED = 4;

/** A row of a toast's buttons. Any of them ends the toast. */
function Buttons({
  note,
  buttons,
  actions,
}: {
  note: Note;
  buttons: Note["actions"];
  actions: ToastActions;
}) {
  if (buttons.length === 0) return null;
  return (
    <div className="note-toast-actions">
      {buttons.map((action) => (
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
  );
}

/** The lines of a "missed" toast: one alarm in a sentence, several as a list. */
export function missedLines(rows: Note["rows"], clock: Clock): string[] {
  const [only] = rows;
  if (rows.length === 1 && only) {
    const at = clockOf(only.atMs, clock);
    return [only.label ? `${only.label}, set for ${at}.` : `Set for ${at}.`];
  }
  const lines = rows.slice(0, LISTED).map((row) => `${row.label || "Alarm"}, ${clockOf(row.atMs, clock)}`);
  if (rows.length > LISTED) lines.push(`and ${String(rows.length - LISTED)} more`);
  return lines;
}

export function Toast({
  note,
  actions,
  ms = TOAST_MS,
  held,
}: {
  note: Note;
  actions: ToastActions;
  ms?: number;
  /**
   * Whether the pointer is on it, where the toast is told so (its window
   * gets no pointer of its own). Left out, the toast sees for itself.
   */
  held?: boolean | undefined;
}) {
  const [seen, setSeen] = useState(false);
  // The keyboard is on one of its buttons: it never goes from under it.
  const [keys, setKeys] = useState(false);
  const stays = note.stays;
  const missed = note.rows.length > 0;
  const kept = !stays && ((held ?? seen) || keys);
  const time = note.more ? Math.max(ms, TWO_QUESTIONS_MS) : ms;
  const { done } = actions;
  const told = useRef(done);
  useEffect(() => {
    told.current = done;
  }, [done]);
  // Its time: from when it shows, and again from when the pointer leaves.
  useEffect(() => {
    if (kept || stays) return undefined;
    const timer = window.setTimeout(() => {
      told.current(note.id);
    }, time);
    return () => {
      window.clearTimeout(timer);
    };
  }, [kept, stays, note.id, time]);
  return (
    <div
      className="note-toast kd-glass"
      role={stays && !missed ? "alert" : "status"}
      aria-live={stays && !missed ? "assertive" : "polite"}
      data-kept={kept}
      data-stays={stays}
      onPointerEnter={() => {
        setSeen(true);
      }}
      onPointerLeave={() => {
        setSeen(false);
      }}
      onFocus={() => {
        setKeys(true);
      }}
      onBlur={(event) => {
        // Still on it when the keyboard only moved to its next button.
        if (!event.currentTarget.contains(event.relatedTarget)) setKeys(false);
      }}
    >
      <div className="note-toast-top">
        <span className="note-toast-icon">
          <Icon name={note.scene ? SCENE_ICON[note.scene] : SOURCE_ICON[note.source]} size={16} />
        </span>
        <div className="note-toast-words">
          <div className="note-toast-meta">
            <span className="note-age">{SOURCE_NAME[note.source]}</span>
            <span className="note-age">
              {missed ? "" : stays ? "Ringing" : kept ? "Kept open" : "now"}
            </span>
          </div>
          <p className="note-title">{note.title}</p>
          {missed ? (
            missedLines(note.rows, note).map((line) => (
              <p key={line} className="note-body">
                {line}
              </p>
            ))
          ) : stays ? (
            <p className="note-body">{`Set for ${clockOf(note.atMs, note)}.`}</p>
          ) : note.body ? (
            <p className="note-body">{note.body}</p>
          ) : null}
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
      <Buttons note={note} buttons={note.actions} actions={actions} />
      {note.more ? (
        // A second question in the same toast: two things to ask at one
        // moment are one toast, never two. Under a hairline, as wide as
        // the toast.
        <div className="note-toast-more">
          <div className="note-toast-words">
            <p className="note-title">{note.more.title}</p>
            {note.more.body ? <p className="note-body">{note.more.body}</p> : null}
          </div>
          <Buttons note={note} buttons={note.more.actions} actions={actions} />
        </div>
      ) : null}
      {kept || stays ? null : (
        // Restarts with the note (the key), and runs for the toast's time.
        <div className="note-toast-time" aria-hidden="true">
          <i key={note.id} style={{ animationDuration: `${String(time)}ms` }} />
        </div>
      )}
    </div>
  );
}
