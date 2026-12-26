import type { ReactNode } from "react";
import { Component, Suspense, useEffect, useMemo } from "react";
import { DockWidgets } from "../dock/DockWidgets";
import { put } from "../widgets/local/saved";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import "../tray/Tray.css";
import "../widgets/styles.css";
import type { LibraryCore, LibraryWidget, Place } from "./core";
import { PREVIEW_ID, sampleCore, sampleDock } from "./sample";

/** Shows the widget's name where its drawing fails without real readings. */
class OrName extends Component<
  { name: string; children: ReactNode },
  { failed: boolean }
> {
  override state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override render() {
    return this.state.failed ? (
      <p className="kd-w-title">{this.props.name}</p>
    ) : (
      this.props.children
    );
  }
}

/**
 * Takes away what a widget saves just by being drawn (UUID keeps its first
 * one). Only where each widget has an entry of its own: what all of a kind
 * share, such as the to-dos, is the user's. The registry holds every
 * widget, so it is loaded here and not with the Settings window.
 */
async function forgetPreview(kind: string) {
  const { LOCAL, isLocal } = await import("../widgets/local/registry");
  if (!isLocal(kind)) return;
  const widget = LOCAL[kind];
  if (!("keeps" in widget)) return;
  put(`${widget.keeps}.${String(PREVIEW_ID)}`, null);
}

const SIZES: Readonly<Record<Exclude<Place, "dock">, WidgetSize>> = {
  s: "S",
  m: "M",
  l: "L",
};

/**
 * A widget as it looks out there, drawn by the widget itself with made-up
 * readings, and the sun of the town it names. Nothing in it can be pressed or focused, and Narrator skips it.
 */
export function Preview({
  widget,
  place,
  calendar,
  searchCities,
  Face,
}: {
  widget: LibraryWidget;
  place: Place;
  calendar: CalendarView;
  searchCities: LibraryCore["searchCities"];
  Face: LibraryCore["Face"];
}) {
  const { kind, name } = widget;
  const local = useMemo(() => ({ ...sampleCore.local, searchCities }), [searchCities]);
  const core = useMemo(() => ({ ...sampleCore, local }), [local]);
  const dock = useMemo(() => ({ ...sampleDock(kind, calendar), local }), [kind, calendar, local]);
  useEffect(() => {
    void forgetPreview(kind);
    return () => {
      void forgetPreview(kind);
    };
  }, [kind, place]);
  if (place === "dock") {
    return (
      <div className="kd-lib-dock" inert>
        <OrName key={kind} name={name}>
          <DockWidgets core={dock} />
        </OrName>
      </div>
    );
  }
  const size = SIZES[place];
  return (
    <div
      className="kd-widget kd-glass kd-glass-drop kd-lib-preview"
      data-size={size}
      inert
    >
      <OrName key={`${kind}-${size}`} name={name}>
        {/* The faces load when the first one is drawn; without this the
            whole window would be empty until then. */}
        <Suspense fallback={null}>
          <Face
            item={{ id: PREVIEW_ID, kind, size, x: 0, y: 0 }}
            calendar={calendar}
            core={core}
          />
        </Suspense>
      </OrName>
    </div>
  );
}
