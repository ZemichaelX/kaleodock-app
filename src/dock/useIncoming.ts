import { useEffect, useRef, useState } from "react";
import type { EditOver, EditTile } from "../edit/core";
import { landing } from "./drag";
import type { Slot } from "./drag";
import type { Editing } from "./editing";

/** A tile dragged out of Edit dock's panel, over the dock. */
export interface Incoming {
  tile: EditTile;
  name: string;
  /** An app's icon; a widget has its glyph. */
  icon: string | null;
  /** The app's own key, if it stands in the dock already. */
  key: string | null;
  to: number;
}

interface Options<List> {
  editing: Editing;
  /** Which of the two this group takes. */
  type: EditTile["type"];
  /** The group's slots at rest, without the tile that comes in, in CSS px of the page. */
  slots: () => Slot[];
  vertical: boolean;
  /** What the core says is in the group: another one once the tile is in. */
  list: List;
  /** Called before each change of place, to move the neighbours from where they were drawn. */
  onPlace?: () => void;
}

/** The longest a tile that was let go keeps its place without word that it is in. */
export const LANDS_WITHIN_MS = 1000;

/**
 * A tile that is dragged in from the panel: which place it has among the
 * group's own, so they move apart for it, and puts it there once it is let
 * go. It stays where it was let go until the core's list has it.
 */
export function useIncoming<List>({ editing, type, slots, vertical, list, onPlace }: Options<List>): Incoming | null {
  const [incoming, setIncoming] = useState<Incoming | null>(null);
  /** The list as the tile was let go. */
  const [landed, setLanded] = useState<{ list: List } | null>(null);
  const now = useRef<Incoming | null>(null);
  const latest = useRef({ list, onPlace });
  useEffect(() => {
    latest.current = { list, onPlace };
  });

  useEffect(() => {
    if (!editing) return undefined;
    let live = true;
    let stop: (() => void) | undefined;
    let late: number | undefined;
    const show = (next: Incoming | null) => {
      if (now.current?.to !== next?.to || (now.current === null) !== (next === null)) latest.current.onPlace?.();
      now.current = next;
      setIncoming(next);
    };
    const hear = (over: EditOver | null) => {
      if (!live) return;
      if (over?.tile.type !== type) {
        if (now.current) show(null);
        return;
      }
      window.clearTimeout(late);
      setLanded(null);
      const scale = window.devicePixelRatio || 1;
      const to = landing(slots(), (vertical ? over.y : over.x) / scale);
      const was = now.current;
      const comes = was === null || typeof over.name === "string";
      if (comes) show({ tile: over.tile, name: over.name ?? "", icon: over.icon ?? null, key: over.key ?? null, to });
      else if (was.to !== to) show({ ...was, to });
      if (!over.dropped) return;
      now.current = null;
      setLanded({ list: latest.current.list });
      editing.put(over.tile, to);
      late = window.setTimeout(() => {
        setIncoming(null);
      }, LANDS_WITHIN_MS);
    };
    void editing.onDragged(hear).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
      window.clearTimeout(late);
      now.current = null;
      setIncoming(null);
      setLanded(null);
    };
  }, [editing, type, slots, vertical]);

  return landed && landed.list !== list ? null : incoming;
}
