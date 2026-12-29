// UUID's state (Figma 272:28628): the one to copy and today's before it.
import type { Store } from "./store";
import { midnight } from "./when";

export interface Uuids {
  id: string;
  /** When it was last copied. */
  copied: number | null;
  earlier: readonly { id: string; at: number }[];
}

const MOST = 5;
const SHAPE = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

const isUuid = (value: unknown): value is string => typeof value === "string" && SHAPE.test(value);

export const uuidStore: Store<Uuids> = {
  prefix: "kd.uuid",
  fresh: () => ({ id: crypto.randomUUID(), copied: null, earlier: [] }),
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { id, copied, earlier } = value as Record<string, unknown>;
    if (!isUuid(id)) return null;
    const list = (Array.isArray(earlier) ? earlier : []) as Partial<Uuids["earlier"][number]>[];
    return {
      id,
      copied: typeof copied === "number" ? copied : null,
      earlier: list.flatMap((one) => (isUuid(one.id) && typeof one.at === "number" ? [{ id: one.id, at: one.at }] : [])).slice(0, MOST),
    };
  },
};

export function today({ earlier }: Uuids, now: number): Uuids["earlier"] {
  const from = midnight(now);
  return earlier.filter(({ at }) => at >= from);
}

export function another(was: Uuids, at: number): Uuids {
  return { id: crypto.randomUUID(), copied: null, earlier: [{ id: was.id, at }, ...today(was, at)].slice(0, MOST) };
}

export const shortUuid = (id: string): string => `${id.slice(0, 4)}…${id.slice(-4)}`;
