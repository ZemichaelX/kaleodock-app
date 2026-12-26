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
import type { KeepAwakeCore } from "../widgets/KeepAwakeWidget";
import type { ClipsCore, LocalCore, Warm } from "../widgets/local/core";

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

export interface Doing {
  keepAwake: Pick<KeepAwakeCore, "read" | "listen">;
  readWarm: () => Promise<Warm | null>;
  readSleep: LocalCore["readSleep"];
  readQuietUntil: LocalCore["readQuietUntil"];
  /** Whether what is copied is kept; never what it is. */
  clips: { paused: () => Promise<boolean>; listen: ClipsCore["listen"] } | undefined;
  /** Stops an alarm that rings, and hears of a stop given elsewhere. */
  alarm: LocalCore["alarm"];
}

/** What the library asks of the core (src-tauri/src/library.rs). */
export interface LibraryCore {
  read: () => Promise<LibraryView | null>;
  listen: (next: (view: LibraryView | null) => void) => Promise<() => void>;
  add: (kind: WidgetKind, place: Place) => void;
  /** Places a widget that waits for room, at its own size or a smaller one. */
  place: (id: number, size: WidgetSize) => Promise<PlaceWaiting>;
  /** Removes a widget that waits for room, and stops what it does. */
  remove: (id: number) => void;
  /** What a widget that waits for room goes on doing, for the ones the core does it for. */
  doing: Doing;
  /**
   * The app's own city list. The previews of Clock and Sunrise and sunset
   * name this PC's town and show its time, so their sun is that town's too.
   */
  searchCities: LocalCore["searchCities"];
  /** The registry's own drawing of a widget (src/widgets/Desktop.tsx). */
  Face: ComponentType<{
    item: WidgetView;
    calendar: CalendarView;
    core: WidgetsCore;
  }>;
}
