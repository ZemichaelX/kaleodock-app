import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { DockWidgets } from "../dock/DockWidgets";
import type { CalendarView, WidgetKind } from "../ipc/bindings";
import { PREVIEW_ID, sampleCore, sampleDock } from "../library/sample";
import { Widget } from "../widgets/Desktop";
import { LOCAL } from "../widgets/local/registry";
import type { LocalKind } from "../widgets/local/registry";
import { ONLINE_NAMES } from "../widgets/online/kinds";
import type { OnlineKind } from "../widgets/online/kinds";

const calendar: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };
/** The ones in neither list: a kind left out here doesn't type-check. */
const FIRST: Record<Exclude<WidgetKind, LocalKind | OnlineKind>, true> = {
  analogClock: true,
  battery: true,
  cpu: true,
  date: true,
  focus: true,
  keepAwake: true,
  memory: true,
  nextEvent: true,
  nowPlaying: true,
  recycleBin: true,
  stopwatch: true,
  weather: true,
  weekNumber: true,
};
/** The clock, the battery and the bin are the dock's own already. */
const NO_TILE = new Set<WidgetKind>(["analogClock", "battery", "date", "keepAwake", "nextEvent", "recycleBin", "weekNumber"]);
const KINDS = [FIRST, LOCAL, ONLINE_NAMES].flatMap(Object.keys) as WidgetKind[];

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

/**
 * The faces scripts/readable.mjs needs from every widget, whatever its own
 * tests draw: all sizes, and the tile of one that has one.
 */
describe("every widget", () => {
  it.each(KINDS)("%s draws at every size and in the dock", async (kind) => {
    for (const size of ["S", "M", "L"] as const) {
      const { container, unmount } = render(
        <div className="kd-widget" data-size={size}>
          <Widget item={{ id: PREVIEW_ID, kind, size, x: 0, y: 0 }} calendar={calendar} core={sampleCore} />
        </div>,
      );
      await waitFor(() => {
        expect(container.querySelector(".kd-widget")?.childElementCount, size).toBeGreaterThan(0);
      });
      unmount();
    }
    const { container } = render(<DockWidgets core={sampleDock(kind, calendar)} />);
    if (NO_TILE.has(kind)) return;
    await waitFor(() => {
      const tile = container.querySelector(".tile");
      expect(tile?.childElementCount).toBeGreaterThan(0);
      expect(tile?.getAttribute("aria-label")).not.toMatch(/loading$/);
    });
  });
});
