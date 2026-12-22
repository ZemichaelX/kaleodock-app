import type { ReactNode } from "react";
import type { WidgetKind } from "../../ipc/bindings";
import type { OnlineCore } from "./core";

/** A dock tile's hook: what it shows and what Narrator reads. */
export type OnlineTile = (props: { id: number; core: OnlineCore; now?: number | undefined }) => {
  label: string;
  face: ReactNode;
  press?: () => void;
};

/** The dock tile of an online widget, or null for a kind without one. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- a stub
export function onlineTile(_kind: WidgetKind): OnlineTile | null {
  return null;
}
