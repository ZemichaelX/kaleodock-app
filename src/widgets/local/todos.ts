// The To-dos widget's state (Figma 103:1403): one list for every To-dos
// widget and tile, kept when they are removed.
import type { Store } from "./store";
import { dateField, daysBetween, fromFields } from "./when";

export interface Todo {
  id: number;
  text: string;
  /** The day it is due, as a date field has it: "2026-12-11". */
  due: string | null;
  /** Date.now() milliseconds when it was ticked. */
  doneAt: number | null;
}

export type Todos = readonly Todo[];

function valid(value: unknown): value is Todo {
  if (typeof value !== "object" || value === null) return false;
  const { id, text, due, doneAt } = value as Record<string, unknown>;
  return typeof id === "number" && typeof text === "string" && (due === null || typeof due === "string") && (doneAt === null || typeof doneAt === "number");
}

export const todoStore: Store<Todos> = {
  prefix: "kd.todos",
  fresh: () => [],
  // One that can't be read doesn't take the others with it.
  read: (value) => (Array.isArray(value) ? value.filter(valid) : null),
};

/** The list without what was ticked before today: it stays short. */
export function kept(list: Todos, now: number): Todos {
  const today = list.filter(({ doneAt }) => doneAt === null || daysBetween(doneAt, now) <= 0);
  return today.length === list.length ? list : today;
}

export type Due = "late" | "today" | "later" | null;

export function dueOf({ due }: Todo, now: number): Due {
  if (due === null) return null;
  const today = dateField(now);
  return due === today ? "today" : due < today ? "late" : "later";
}

/** Today's list: everything but what is due another day. */
export function forToday(list: Todos, now: number): Todos {
  return list.filter((todo) => todo.doneAt !== null || dueOf(todo, now) !== "later");
}

export const undone = (list: Todos) => list.filter(({ doneAt }) => doneAt === null);

/** Due today or before, still to do. */
export const pressing = (list: Todos, now: number) => undone(list).filter((todo) => ["late", "today"].includes(dueOf(todo, now) ?? ""));

const RANK = { late: 0, today: 1, none: 2, later: 3 } as const;

/** The one to do next: what is due first, then the order they were added in. */
export function nextUp(list: Todos, now: number): Todo | undefined {
  const rank = (todo: Todo) => RANK[dueOf(todo, now) ?? "none"];
  return undone(list).reduce<Todo | undefined>((best, todo) => {
    if (!best) return todo;
    const by = rank(todo) - rank(best) || (todo.due ?? "").localeCompare(best.due ?? "");
    return by < 0 ? todo : best;
  }, undefined);
}

/** The `room` rows a short list shows: what is left, and what was ticked since `now`'s minute began, then the ticked. */
export function shown(list: Todos, now: number, room: number): Todos {
  const live = list.filter(({ doneAt }) => doneAt === null || doneAt >= now);
  const picked = new Set([...live, ...list.filter((todo) => !live.includes(todo))].slice(0, room));
  return list.filter((todo) => picked.has(todo));
}

export function tick(list: Todos, id: number, at: number): Todos {
  return kept(list, at).map((todo) => (todo.id === id ? { ...todo, doneAt: todo.doneAt === null ? at : null } : todo));
}

/** Adds one, or changes the one with `id`. */
export function write(list: Todos, id: number | null, text: string, due: string | null, at: number): Todos {
  const words = text.trim();
  if (words === "") return list;
  const live = kept(list, at);
  if (id !== null) return live.map((todo) => (todo.id === id ? { ...todo, text: words, due } : todo));
  return [...live, { id: Math.max(0, ...live.map((todo) => todo.id)) + 1, text: words, due, doneAt: null }];
}

export const drop = (list: Todos, id: number): Todos => list.filter((todo) => todo.id !== id);

/** The day a date field holds, at its start; null while it can't be read. */
export const dayOf = (due: string): number | null => fromFields(due, "00:00");
