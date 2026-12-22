import type { ReactNode } from "react";
import { Component, useMemo } from "react";
import { DockWidgets } from "../dock/DockWidgets";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import "../tray/Tray.css";
import "../widgets/widgets.css";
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

const SIZES: Readonly<Record<Exclude<Place, "dock">, WidgetSize>> = {
  s: "S",
  m: "M",
  l: "L",
};

/**
 * A widget as it looks out there, drawn by the widget itself with made-up
 * readings. Nothing in it can be pressed or focused, and Narrator skips it.
 */
export function Preview({
  widget,
  place,
  calendar,
  Face,
}: {
  widget: LibraryWidget;
  place: Place;
  calendar: CalendarView;
  Face: LibraryCore["Face"];
}) {
  const { kind, name } = widget;
  const dock = useMemo(() => sampleDock(kind, calendar), [kind, calendar]);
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
        <Face
          item={{ id: PREVIEW_ID, kind, size, x: 0, y: 0 }}
          calendar={calendar}
          core={sampleCore}
        />
      </OrName>
    </div>
  );
}
