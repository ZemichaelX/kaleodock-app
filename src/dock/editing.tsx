import { createContext, use, useEffect, useMemo, useState } from "react";
import { Icon } from "../design/Icon";
import type { DockEditCore } from "../edit/core";
import type { PanelView } from "../ipc/core";
import "./editing.css";

/** Edit dock's side of the core while the dock is edited (KD-417); null: it isn't. */
export type Editing = (DockEditCore & {
  /** Has Narrator say it. */
  say: (words: string) => void;
}) | null;

export const EditingDock = createContext<Editing>(null);

/** The name of the widget a tile belongs to, for its minus. */
export const TileName = createContext("");

function nextMinus(from: HTMLElement): HTMLElement | undefined {
  const all = [...(from.closest("nav")?.querySelectorAll<HTMLElement>(".dock-minus") ?? [])];
  const at = all.indexOf(from);
  return all[at + 1] ?? all[at - 1];
}

/** The minus in the corner of an app or a widget that can go: 18 px drawn, 24 to hit. */
export function Minus({ name, onPress }: { name: string; onPress: () => void }) {
  return (
    <button
      type="button"
      className="dock-minus"
      aria-label={`Take ${name} out of the dock`}
      onPointerDown={(event) => {
        // Not the start of a drag.
        event.stopPropagation();
      }}
      onClick={(event) => {
        event.stopPropagation();
        // From the keyboard: on to the next one, as this one goes.
        if (event.detail === 0) nextMinus(event.currentTarget)?.focus();
        onPress();
      }}
    >
      <Icon name="minus" size={12} />
    </button>
  );
}

export function useEditing(): Editing {
  return use(EditingDock);
}

/** `core` for as long as Edit dock's panel is open, and what Narrator is to say. */
export function useDockEdited(core: DockEditCore | undefined): { editing: Editing; said: string } {
  const [panel, setPanel] = useState<PanelView | null>(null);
  const [said, say] = useState("");
  useEffect(() => {
    if (!core) return undefined;
    let live = true;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .onPanel((next) => {
        heard = true;
        if (live) setPanel(next);
      })
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      });
    void core.getPanel().then((now) => {
      if (live && !heard) setPanel(now);
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);
  const open = panel?.kind === "edit" && panel.stage !== "leave";
  const editing = useMemo(() => (open && core ? { ...core, say } : null), [open, core]);
  return { editing, said };
}
