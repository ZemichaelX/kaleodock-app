import { act, render } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Suspense } from "react";
import type { ReactNode } from "react";
import { DockWidgets } from "../dock/DockWidgets";
import type { CalendarView, WidgetKind, WidgetSize } from "../ipc/bindings";
import { PREVIEW_ID, sampleCore, sampleDock } from "../library/sample";
import { runTogether } from "../test/narrator";
import { Widget } from "./Desktop";
import { LOCAL } from "./local/registry";
import type { LocalKind } from "./local/registry";
import { ONLINE_NAMES } from "./online/kinds";
import type { OnlineKind } from "./online/kinds";

const FIRST = {
  date: 0,
  analogClock: 0,
  weekNumber: 0,
  memory: 0,
  cpu: 0,
  battery: 0,
  keepAwake: 0,
  recycleBin: 0,
  nowPlaying: 0,
  focus: 0,
  weather: 0,
  stopwatch: 0,
  nextEvent: 0,
} satisfies Record<Exclude<WidgetKind, LocalKind | OnlineKind>, 0>;
/** Online widgets whose rows still run together. Take one off the list with its fix; add none. */
const TO_FIX: readonly WidgetKind[] = ["fiveDayForecast", "githubChecks", "githubPulls", "githubStars", "joinMeeting", "netlifyDeploys"];
const KINDS = ([FIRST, LOCAL, ONLINE_NAMES].flatMap((kinds) => Object.keys(kinds)) as WidgetKind[]).filter((kind) => !TO_FIX.includes(kind));
const SIZES: WidgetSize[] = ["S", "M", "L"];
const calendar: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };

async function settle() {
  for (let turn = 0; turn < 5; turn += 1) {
    await act(async () => {
      await Promise.resolve();
    });
  }
}

beforeEach(() => {
  window.localStorage.clear();
});

describe("Narrator", () => {
  it.each(KINDS)("reads every row of %s with its parts apart", async (kind) => {
    const found: string[] = [];
    for (const size of SIZES) {
      const { container, unmount } = render(
        <Suspense fallback={null}>
          <Widget item={{ id: PREVIEW_ID, kind, size, x: 0, y: 0 }} calendar={calendar} core={sampleCore} />
        </Suspense>,
      );
      await vi.waitFor(() => {
        expect(container.textContent || container.querySelector("svg")).toBeTruthy();
      });
      await settle();
      found.push(...runTogether(container).map((text) => `${size}: ${text}`));
      unmount();
    }
    const dock = render(<DockWidgets core={sampleDock(kind, calendar)} />);
    await settle();
    found.push(...runTogether(dock.container).map((text) => `Dock: ${text}`));
    expect(found).toEqual([]);
  });

  it("hears where two texts of a row meet", () => {
    const row = (inside: ReactNode) => runTogether(render(<div role="listitem">{inside}</div>).container);
    const app = <span>Explorer</span>;
    expect(row(<>{app}<span>131 MB</span></>)).toEqual(["Explorer131 MB"]);
    expect(row(<>{app} <span>131 MB</span></>)).toEqual([]);
    expect(row(<>{app}<span aria-hidden="true">131 MB</span></>)).toEqual([]);
    expect(row(<span>{131} MB</span>)).toEqual([]);
    expect(runTogether(render(<div role="listitem" aria-label="Explorer, 131 MB">{app}<span>131 MB</span></div>).container)).toEqual([]);
  });
});
