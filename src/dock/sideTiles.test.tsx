import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, WidgetKind } from "../ipc/bindings";
import { sampleDock } from "../library/sample";
import { LOCAL } from "../widgets/local/registry";
import type { LocalKind } from "../widgets/local/registry";
import { ONLINE_NAMES } from "../widgets/online/kinds";
import type { OnlineKind } from "../widgets/online/kinds";
import { Figure } from "../widgets/online/tile";
import { DockWidgets } from "./DockWidgets";
import { Fit, Small } from "./Small";
import { fitsSmallTile, layOutSmallTiles } from "../test/smallTile";
import { brief } from "./brief";
import { Side } from "./side";

const calendar: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };
/** The kinds in neither list: one left out here doesn't type-check. */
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
const KINDS = [FIRST, LOCAL, ONLINE_NAMES].flatMap(Object.keys) as WidgetKind[];

/** What the small tile draws of a tile's children (DockWidgets.css). */
const KEPT = ":scope > :is(svg:not(.dock-w-spark), img, button, .dock-w-figure, [data-side])";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("a dock on a side edge", () => {
  it.each(KINDS)("keeps %s: a glyph over a value, and the rest in its tooltip", async (kind) => {
    const { container } = render(<DockWidgets core={sampleDock(kind, calendar)} side />);
    await waitFor(() => {
      const tile = container.querySelector<HTMLElement>(".dock-w");
      const drawn = [...(tile?.querySelectorAll(KEPT) ?? [])];
      const values = drawn.filter((one) => one.matches('.dock-w-figure, button, [data-side="body"], .dock-w-ring, .kl-wave'));
      const glyphs = drawn.filter((one) => one.matches('svg, img, [data-side="glyph"]'));
      expect(glyphs, "glyph").toHaveLength(1);
      expect(values.length, "value").toBeGreaterThan(0);
      expect(values.filter((one) => one.matches(".dock-w-figure")).length, "figures").toBeLessThan(2);
      for (const one of values) if (one.matches(".dock-w-figure")) expect(one.textContent).not.toBe("");
      expect(tile?.title).toBe(tile?.getAttribute("aria-label"));
    });
  });
});

describe("what is wrong with a small tile's reading", () => {
  const say = { short: "Offline", long: "offline, 2 h old" };
  const drawn = (side: boolean, tile: React.ReactNode) =>
    [...render(<Side value={side}>{tile}</Side>).container.children].map((one) => `${one.className}: ${one.textContent}`);

  it("is its value before there is one, and never takes the place of one", () => {
    expect(drawn(true, <Figure say={say} />)).toEqual(["dock-w-figure: Offline"]);
    expect(drawn(true, <Figure value="23" tail="°" unit="12°" say={say} />)).toEqual(["dock-w-figure: 23°"]);
    expect(drawn(false, <Figure value="23" tail="°" unit="12°" say={say} />)).toEqual(["dock-w-figure: 23°", "dock-w-label: Offline"]);
    expect(drawn(true, <Figure say={null} />)).toEqual([]);
  });
});

/** Text 6 px a letter, in a box of 42. */
function lettersOf6() {
  vi.spyOn(Range.prototype, "getBoundingClientRect").mockImplementation(function (this: Range) {
    return new DOMRect(0, 0, this.toString().length * 6, 14);
  });
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, 0, 42, 14));
}

describe("a tile's value", () => {
  const drawn = (side: boolean, tile: React.ReactNode) => render(<Side value={side}>{tile}</Side>).container;

  it("steps down to the first form that fits a small tile, and stays whole on a wide one", () => {
    lettersOf6();
    const tile = <Fit figure="Downloading" short={["Fetching", "1 now", "1"]} />;
    expect(drawn(true, tile).textContent).toBe("1 now");
    expect(drawn(false, tile).textContent).toBe("Downloading");
  });

  it("is written whole again once it fits", () => {
    lettersOf6();
    const { container, rerender } = render(<Side value><Fit figure="1,234.567" short={brief(1234.567, ["en"])} /></Side>);
    expect(container.textContent).toBe("1.235K");
    rerender(<Side value><Fit figure="1,234" short={brief(1234, ["en"])} /></Side>);
    expect(container.textContent).toBe("1,234");
  });

  it("of a tile that is words on a wide dock shows on a side one only", () => {
    const tile = <Small icon="clock" forms={["Note"]} />;
    expect(drawn(true, tile).textContent).toBe("Note");
    expect(drawn(true, tile).querySelector("svg")).not.toBeNull();
    expect(drawn(false, tile).childElementCount).toBe(0);
  });

  it("gets shorter, never cut, when it is a long number", () => {
    expect(brief(1_234_567, ["en"])).toEqual(["1.235M", "1.23M", "1.2M"]);
    expect(brief(0.01109, ["en"])).toEqual(["0.01109", "0.0111", "0.011"]);
    expect(brief(0.000012345, ["en"])[1]).toBe("1.23E-5");
    expect(brief(0, ["en"])[0]).toBe("0");
  });
});

describe("a small tile is never its glyph alone (KD-143)", () => {
  const now = new Date(2026, 11, 7, 10, 0).getTime();
  const figure = async (core: ReturnType<typeof sampleDock>) => {
    layOutSmallTiles();
    const { container } = render(<DockWidgets core={core} side />);
    await waitFor(() => {
      expect(container.querySelector(".dock-w .dock-w-figure")?.textContent).toMatch(/[^\u2013]/);
    });
    const tile = container.querySelector(".dock-w");
    expect(tile?.hasAttribute("data-tight"), tile?.getAttribute("aria-label") ?? "").toBe(false);
    return tile?.querySelector(".dock-w-figure")?.textContent;
  };

  it.each([
    [1, "en-GB", "1 day"],
    [2, "en-GB", "Wed"],
    [2, "am-ET", undefined],
    [5, "de-DE", undefined],
    [6, "pt-PT", undefined],
  ])("Join meeting, %s days ahead in %s", async (days, locale, said) => {
    vi.spyOn(Date, "now").mockReturnValue(now);
    const core = sampleDock("joinMeeting", { ...calendar, locale });
    const startMs = now + days * 86_400_000;
    const call = { title: "Call", startMs, endMs: startMs + 1_800_000, allDay: false, location: null, notes: null, link: "https://meet.example.com/a", guests: [] };
    const meetings = { ...core.online.meetings, read: () => Promise.resolve({ connected: true, name: "Work", updatedMs: now, failed: false, events: [call] }) };
    const shown = await figure({ ...core, online: { ...core.online, meetings } });
    if (said) expect(shown).toBe(said);
  });

  it.each([
    ["WDJB-MJHT", "WDJB\u2011\u200bMJHT"],
    ["WMWM-NGQH", "Code"],
    ["WDMH-MJHT", "WDMH\u200bMJHT"],
  ])("GitHub's code %s", async (code, said) => {
    const core = sampleDock("githubStars", calendar);
    const github = { ...core.online.github, account: () => Promise.resolve({ state: "code" as const, code }) };
    expect(await figure({ ...core, online: { ...core.online, github } } as typeof core)).toBe(said);
  });

  it("Bluetooth on a PC without it", async () => {
    const core = sampleDock("bluetooth", calendar);
    await figure({ ...core, local: { ...core.local, readRadios: () => Promise.resolve({ wifi: "on", bluetooth: null }) } });
  });

  it("the check every other test's tiles go through says which text is too wide", () => {
    expect(["Tomorrow", "Downloading", "1 2 3 4 5 6 7 8 9 0 1 2"].map(fitsSmallTile)).toEqual([false, false, false]);
    expect(["1 day", "No link", "9:41 PM", "100%"].map(fitsSmallTile)).toEqual([true, true, true, true]);
    expect(() => render(<Fit figure="Tomorrow" />)).toThrow(/no form of "Tomorrow" fits/);
  });
});
