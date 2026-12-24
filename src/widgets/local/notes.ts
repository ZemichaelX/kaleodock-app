// The Quick note widget's state (Figma 66:2683): the user's notes, the open
// one first. One set for every Quick note, kept when the widget is removed.
import { unmarked } from "../apart";
import type { Store } from "./store";

export interface NoteItem {
  id: number;
  text: string;
  done: boolean;
}

export interface Note {
  id: number;
  text: string;
  items: readonly NoteItem[];
  /** Date.now() milliseconds of the last change; null for one never written in. */
  edited: number | null;
}

/** Never empty: the first is the one shown. */
export type Notes = readonly Note[];

const blank = (id: number): Note => ({ id, text: "", items: [], edited: null });

export const isBlank = (note: Note) => note.text.trim() === "" && note.items.length === 0;

function item(value: unknown): value is NoteItem {
  if (typeof value !== "object" || value === null) return false;
  const { id, text, done } = value as Record<string, unknown>;
  return typeof id === "number" && typeof text === "string" && typeof done === "boolean";
}

function note(value: unknown): Note[] {
  if (typeof value !== "object" || value === null) return [];
  const { id, text, items, edited } = value as Record<string, unknown>;
  if (typeof id !== "number" || typeof text !== "string") return [];
  return [{ id, text, items: Array.isArray(items) ? items.filter(item) : [], edited: typeof edited === "number" ? edited : null }];
}

export const noteStore: Store<Notes> = {
  prefix: "kd.notes",
  fresh: () => [blank(1)],
  read: (value) => {
    const read = Array.isArray(value) ? value.flatMap(note) : [];
    return read.length > 0 ? read : null;
  },
};

const nextId = (list: readonly { id: number }[]) => Math.max(0, ...list.map(({ id }) => id)) + 1;

/** Changes the open note. */
function edit(notes: Notes, at: number, change: (open: Note) => Note): Notes {
  const [open, ...rest] = notes;
  return open ? [{ ...change(open), edited: at }, ...rest] : notes;
}

export const retitle = (notes: Notes, text: string, at: number) => edit(notes, at, (open) => ({ ...open, text }));

export function addItem(notes: Notes, text: string, at: number): Notes {
  const words = text.trim();
  if (words === "") return notes;
  return edit(notes, at, (open) => ({ ...open, items: [...open.items, { id: nextId(open.items), text: words, done: false }] }));
}

export function tickItem(notes: Notes, id: number, at: number): Notes {
  return edit(notes, at, (open) => ({ ...open, items: open.items.map((one) => (one.id === id ? { ...one, done: !one.done } : one)) }));
}

/** New words for an item; none takes it out. */
export function writeItem(notes: Notes, id: number, text: string, at: number): Notes {
  const words = text.trim();
  return edit(notes, at, (open) => ({
    ...open,
    items: words === "" ? open.items.filter((one) => one.id !== id) : open.items.map((one) => (one.id === id ? { ...one, text: words } : one)),
  }));
}

/** A clean note in front; the ones before it stay. */
export function newNote(notes: Notes): Notes {
  const open = notes[0];
  if (open && isBlank(open)) return notes;
  return [blank(nextId(notes)), ...notes.filter((one) => !isBlank(one))];
}

export function openNote(notes: Notes, id: number): Notes {
  const picked = notes.find((one) => one.id === id);
  if (!picked) return notes;
  return [picked, ...notes.filter((one) => one !== picked && !isBlank(one))];
}

export function removeNote(notes: Notes, id: number): Notes {
  const rest = notes.filter((one) => one.id !== id);
  return rest.length > 0 ? rest : [blank(nextId(notes))];
}

/** A note in a line: its words, else its first item. */
export function lineOf({ text, items }: Note): string {
  const words = unmarked(text).trim().replace(/\s+/g, " ");
  return words === "" ? unmarked(items[0]?.text ?? "") : words;
}
