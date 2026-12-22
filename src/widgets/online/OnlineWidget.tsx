import type { CalendarView, WidgetKind, WidgetSize, WidgetView } from "../../ipc/bindings";
import type { OnlineCore } from "./core";

export interface OnlineWidgetProps {
  id: number;
  kind: WidgetKind;
  size: WidgetSize;
  calendar: CalendarView;
  core: OnlineCore;
}

/** An online widget's face, by its kind (lane 3 fills these in). */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- a stub
export function OnlineWidget(_props: OnlineWidgetProps) {
  return null;
}

/** Forgets what removed widgets kept (a repository, a place). */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- a stub
export function pruneOnline(_items: readonly WidgetView[]): void {
  // Nothing is kept yet.
}
