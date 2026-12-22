import type { ComponentType } from "react";
import type {
  CalendarView,
  PlaceWaiting,
  WidgetKind,
  WidgetSize,
  WidgetsView,
  WidgetView,
} from "../ipc/bindings";
import type { WidgetsCore } from "../ipc/core";

/** Where a widget goes: the desktop at a size, or the dock. */
export type Place = "s" | "m" | "l" | "dock";

/** A kind in the widget registry (kaleo-core widgets.rs). */
export interface LibraryWidget {
  kind: WidgetKind;
  name: string;
  /** It has a dock tile. */
  docks: boolean;
}

export interface LibraryView {
  /** Every kind the app can draw, in the registry's order. */
  widgets: LibraryWidget[];
  /** The widgets that are out now. */
  out: WidgetsView;
}

/** What the library asks of the core (src-tauri/src/library.rs). */
export interface LibraryCore {
  read: () => Promise<LibraryView | null>;
  listen: (next: (view: LibraryView | null) => void) => Promise<() => void>;
  add: (kind: WidgetKind, place: Place) => void;
  /** Places a widget that waits for room, at its own size or a smaller one. */
  place: (id: number, size: WidgetSize) => Promise<PlaceWaiting>;
  /** The registry's own drawing of a widget (src/widgets/Desktop.tsx). */
  Face: ComponentType<{
    item: WidgetView;
    calendar: CalendarView;
    core: WidgetsCore;
  }>;
}
