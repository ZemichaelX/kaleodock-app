import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Glyph } from "./Glyph";
import { Area, Chip, Field, Form, Head, TextButton } from "./parts";
import type { Stickies, Sticky } from "./stickies";
import { MOST_STICKIES, byWhen, stick, stickyStore } from "./stickies";
import { useStore } from "./store";
import { useTick } from "./ticker";

interface StickyWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  notes?: Stickies;
  now?: number;
}

function Editor({ was, takeKeyboard, onSave, onCancel, onRemove }: {
  was: Sticky | undefined;
  takeKeyboard: () => void;
  onSave: (text: string, due: string | null) => void;
  onCancel: () => void;
  onRemove: () => void;
}) {
  const [text, setText] = useState(was?.text ?? "");
  const [due, setDue] = useState(was?.due ?? "");
  return (
    <Form
      ready={text.trim() !== ""}
      takeKeyboard={takeKeyboard}
      onSave={() => {
        onSave(text, due === "" ? null : due);
      }}
      onCancel={onCancel}
      onRemove={was ? onRemove : undefined}
    >
      <Area label="Write a note" value={text} most={300} onChange={setText} autoFocus />
      <Field type="date" label="A day, if it has one" value={due} onChange={setDue} />
    </Form>
  );
}

/**
 * Sticky note (Figma 212:341): S is one note, M two, L a board of four.
 * Each widget keeps its own. Press a note to change it.
 */
export function StickyWidget({ id, size, calendar, takeKeyboard, notes: fixed, now: fixedNow }: StickyWidgetProps) {
  const [notes, set] = useStore(stickyStore, id, fixed);
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const now = useTick(notes.some(({ due }) => due !== null) ? "minute" : null, fixedNow);

  if (editing !== null) {
    const was = notes.find((one) => one.id === editing);
    const close = () => {
      setEditing(null);
    };
    return (
      <div className="kl" data-size={size}>
        {size === "L" ? <Head icon="note" title={was ? "Change note" : "New sticky note"} /> : null}
        <Editor
          key={editing}
          was={was}
          takeKeyboard={takeKeyboard}
          onSave={(text, due) => {
            set((had) => stick(had, was?.id ?? null, text, due));
            close();
          }}
          onCancel={close}
          onRemove={() => {
            set((had) => had.filter((one) => one.id !== was?.id));
            close();
          }}
        />
      </div>
    );
  }

  const add = () => {
    setEditing("new");
  };
  const room = size === "S" ? 1 : size === "M" ? 2 : MOST_STICKIES;
  const cells = Array.from({ length: room }, (_, at) => notes[at] ?? null);
  const board = (
    <span className="kl-board" data-size={size} role="list">
      {cells.map((note, at) => {
        const when = note && (byWhen(note, calendar.locale, now) ?? (size === "S" ? "Pinned to desktop" : null));
        return (
          <span key={note?.id ?? `empty ${String(at)}`} role="listitem">
            {note ? (
              <button
                type="button"
                className="kl-sticky"
                // Light and dark alternate over the board, as on a chequerboard.
                data-tint={at === 0 || at === 3 ? "" : undefined}
                aria-label={`${note.text}${when === null ? "" : `. ${when}`}. Change note`}
                onClick={() => {
                  setEditing(note.id);
                }}
              >
                <span className={size === "S" && note.text.length <= 40 ? "kl-sticky-big" : "kd-w-title"} dir="auto">{note.text}</span>
                {when === null ? null : <span className="kd-w-caption">{when}</span>}
              </button>
            ) : at === notes.length ? (
              <button type="button" className="kl-sticky" data-empty="" onClick={add}>
                <Glyph name="add" size={16} />
                <span className="kd-w-label">{notes.length === 0 ? "Write a note" : "New note"}</span>
              </button>
            ) : (
              <button type="button" className="kl-sticky" data-empty="" aria-label="New note" title="New note" onClick={add}>
                <Glyph name="add" size={16} />
              </button>
            )}
          </span>
        );
      })}
    </span>
  );
  if (size !== "L") {
    return (
      <div className="kl" data-size={size}>
        {board}
      </div>
    );
  }
  return (
    <div className="kl kl-gap-8" data-size="L">
      <span className="kl-head kl-head-chip">
        <Head icon="note" title="Sticky notes" />
        <Chip icon="note">{notes.length === 1 ? "1 note" : `${String(notes.length)} notes`}</Chip>
      </span>
      {board}
      <TextButton icon="add" disabled={notes.length >= MOST_STICKIES} onClick={add}>
        New sticky note
      </TextButton>
    </div>
  );
}
