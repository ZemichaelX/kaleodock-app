import { useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Glyph } from "./Glyph";
import type { Note, NoteItem, Notes } from "./notes";
import { addItem, isBlank, lineOf, newNote, noteStore, openNote, removeNote, retitle, tickItem, writeItem } from "./notes";
import { Area, ChipButton, GlyphButton, Head, TextButton } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { dayMonth, daysBetween, timeText } from "./when";

interface QuickNoteWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  notes?: Notes;
  now?: number;
}

function editedText({ edited }: Note, calendar: CalendarView, now: number): string {
  if (edited === null) return "Stays on this PC";
  return `Edited ${daysBetween(edited, now) === 0 ? timeText(calendar, edited) : dayMonth(calendar.locale, edited)}`;
}

/** A line of the list, typed over in place; emptied, it goes. */
function Item({ item, takeKeyboard, onTick, onWrite }: { item: NoteItem; takeKeyboard: () => void; onTick: () => void; onWrite: (text: string) => void }) {
  const [text, setText] = useState<string | null>(null);
  return (
    <span className="kl-item" role="listitem" aria-label={item.text} data-done={item.done ? "" : undefined}>
      <button type="button" role="checkbox" className="kl-plain kl-round" aria-checked={item.done} aria-label={item.text} onClick={onTick}>
        {item.done ? <Glyph name="check" size={12} /> : null}
      </button>
      <input
        className="kd-w-body"
        dir="auto"
        aria-label={`Change ${item.text}`}
        maxLength={120}
        spellCheck={false}
        value={text ?? item.text}
        onFocus={takeKeyboard}
        onChange={(event) => {
          setText(event.target.value);
        }}
        onBlur={() => {
          if (text !== null && text !== item.text) onWrite(text);
          setText(null);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
        }}
      />
    </span>
  );
}

function NewItem({ takeKeyboard, onAdd }: { takeKeyboard: () => void; onAdd: (text: string) => void }) {
  const [text, setText] = useState("");
  const add = () => {
    if (text.trim() !== "") onAdd(text);
    setText("");
  };
  return (
    <span className="kl-item" role="listitem" data-new="">
      <Glyph name="add" size={16} />
      <input
        className="kd-w-body"
        dir="auto"
        aria-label="Add an item"
        placeholder="Add an item"
        maxLength={120}
        spellCheck={false}
        value={text}
        onFocus={takeKeyboard}
        onChange={(event) => {
          setText(event.target.value);
        }}
        onBlur={add}
        onKeyDown={(event) => {
          if (event.key === "Enter") add();
        }}
      />
    </span>
  );
}

/** Every note, to open one or throw it away. */
function AllNotes({ size, calendar, notes, now, onOpen, onNew, onRemove, onClose }: {
  size: WidgetSize;
  calendar: CalendarView;
  notes: Notes;
  now: number;
  onOpen: (id: number) => void;
  onNew: () => void;
  onRemove: (id: number) => void;
  onClose: () => void;
}) {
  return (
    <div
      className="kl kl-gap-8"
      data-size={size}
      onKeyDown={(event) => {
        if (event.key === "Escape") onClose();
      }}
    >
      <span className="kl-head">
        <button type="button" className="kl-plain" aria-label="Notes. Close the list" onClick={onClose}>
          <Head icon="edit" title="Notes" />
        </button>
        <ChipButton icon="add" label="New note" onClick={onNew} />
      </span>
      <span className="kl-scroll" role="list">
        {notes.map((note) => (
          <span key={note.id} className="kl-note-row" role="listitem" aria-label={isBlank(note) ? "New note" : lineOf(note)}>
            <button
              type="button"
              className="kl-choice kd-w-label"
              aria-label={[isBlank(note) ? "New note" : lineOf(note), size === "S" || note.edited === null ? "" : editedText(note, calendar, now)].filter(Boolean).join(", ")}
              onClick={() => {
                onOpen(note.id);
              }}
            >
              <span className="kl-choice-name">{isBlank(note) ? "New note" : lineOf(note)}</span>
              {size === "S" || note.edited === null ? null : <span className="kd-w-caption kl-keep">{editedText(note, calendar, now).slice("Edited ".length)}</span>}
            </button>
            {size === "S" || isBlank(note) ? null : (
              <GlyphButton
                icon="trash"
                label={`Remove ${lineOf(note)}`}
                onClick={() => {
                  onRemove(note.id);
                }}
              />
            )}
          </span>
        ))}
      </span>
    </div>
  );
}

/**
 * Quick note (Figma 66:2683): the text is typed into where it stands and
 * saved as it is typed. L adds a checklist. Press the title for the other notes.
 */
export function QuickNoteWidget({ size, calendar, takeKeyboard, notes: fixed, now: fixedNow }: QuickNoteWidgetProps) {
  const [notes, set] = useStore(noteStore, 0, fixed);
  const [listing, setListing] = useState(false);
  // "Edited 9:40" turns into the day at midnight.
  const now = useTick(notes[0]?.edited == null ? null : "minute", fixedNow);
  const open = notes[0];
  if (!open) return null;
  const fresh = () => {
    set(newNote);
    setListing(false);
  };

  if (listing) {
    return (
      <AllNotes
        size={size}
        calendar={calendar}
        notes={notes}
        now={now}
        onOpen={(id) => {
          set((had) => openNote(had, id));
          setListing(false);
        }}
        onNew={fresh}
        onRemove={(id) => {
          set((had) => removeNote(had, id));
        }}
        onClose={() => {
          setListing(false);
        }}
      />
    );
  }

  const title = (
    <button
      type="button"
      className="kl-plain"
      aria-label="Note. Show all notes"
      onClick={() => {
        setListing(true);
      }}
    >
      <Head icon="edit" title="Note" />
    </button>
  );
  const edited = editedText(open, calendar, now);
  // A few words are set large, as in Figma; more of them smaller, so more shows.
  const long = open.text.length > (size === "S" ? 42 : size === "M" ? 90 : 120) || open.text.split("\n").length > (size === "L" ? 4 : 3);
  const words = (
    <Area
      key={open.id}
      label="Write a note"
      value={open.text}
      className={`kl-words ${long ? "kd-w-body" : "kd-w-display-s"}`}
      onFocus={takeKeyboard}
      onChange={(text) => {
        set((had, at) => retitle(had, text, at));
      }}
    />
  );

  if (size === "S") {
    return (
      <div className="kl kl-gap-8" data-size="S">
        {title}
        {words}
        <span className="kd-w-caption">{edited}</span>
      </div>
    );
  }

  if (size === "M") {
    const next = open.items.find(({ done }) => !done);
    return (
      <div className="kl kl-gap-8" data-size="M">
        <span className="kl-head">
          {title}
          <span className="kd-w-caption kl-keep">{edited}</span>
        </span>
        {words}
        <span className="kl-between">
          <span className="kd-w-body kl-cut kl-quiet" dir="auto">{next?.text}</span>
          <GlyphButton icon="add" label="New note" onClick={fresh} />
        </span>
      </div>
    );
  }

  const done = open.items.filter((item) => item.done).length;
  const items = open.items.length;
  return (
    <div className="kl" data-size="L">
      <span className="kl-head">
        {title}
        <span className="kd-w-caption kl-keep">{edited}</span>
      </span>
      <span className="kl-body">
        {words}
        <span className="kl-well kl-items kl-scroll" role="list">
          {open.items.map((item) => (
            <Item
              key={`${String(open.id)} ${String(item.id)}`}
              item={item}
              takeKeyboard={takeKeyboard}
              onTick={() => {
                set((had, at) => tickItem(had, item.id, at));
              }}
              onWrite={(text) => {
                set((had, at) => writeItem(had, item.id, text, at));
              }}
            />
          ))}
          <NewItem
            key={open.id}
            takeKeyboard={takeKeyboard}
            onAdd={(text) => {
              set((had, at) => addItem(had, text, at));
            }}
          />
        </span>
      </span>
      <span className="kl-between">
        <span className="kd-w-label">{items === 0 ? "No items yet" : `${String(items)} ${items === 1 ? "item" : "items"}, ${String(done)} done`}</span>
        <TextButton icon="add" onClick={fresh}>
          New note
        </TextButton>
      </span>
    </div>
  );
}
