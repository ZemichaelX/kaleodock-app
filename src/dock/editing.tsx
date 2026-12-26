import { createContext, use } from "react";
import { Icon } from "../design/Icon";
import "./editing.css";

/** What the dock does with a minus while it is edited (KD-417); null: it isn't. */
export interface Editing {
  takeOutApp: (key: string) => void;
  takeOutWidget: (id: number) => void;
}

export const EditingDock = createContext<Editing | null>(null);

/** The name of the widget a tile belongs to, for its minus. */
export const TileName = createContext("");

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
        onPress();
      }}
    >
      <Icon name="minus" size={12} />
    </button>
  );
}

export function useEditing(): Editing | null {
  return use(EditingDock);
}
