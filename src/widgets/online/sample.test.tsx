import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { quietOnlineCore } from "./quiet";
import { OnlineFace } from "./registry";
import { sampleOnlineCore } from "./sample";
import { OnlineTile } from "./tiles";
import { ONLINE_NAMES } from "./kinds";
import type { OnlineKind } from "./kinds";

const calendar = { locale: "en-US", hour12: true } as CalendarView;

/** The library draws every widget with these readings (src/library/Preview.tsx). */
describe("the library's previews", () => {
  it.each(Object.keys(ONLINE_NAMES) as OnlineKind[])("draw %s at every size and in the dock", async (kind) => {
    for (const size of ["S", "M", "L"] as const) {
      const { container, unmount } = render(
        <OnlineFace id={0} kind={kind} size={size} calendar={calendar} core={sampleOnlineCore} />,
      );
      await act(() => Promise.resolve());
      // One that starts with an address to type shows its field.
      expect(container.textContent !== "" || container.querySelector("input") !== null, size).toBe(true);
      unmount();
    }
    const { container } = render(
      <OnlineTile id={0} kind={kind} calendar={calendar} core={sampleOnlineCore} frame={({ label, children }) => <div aria-label={label}>{children}</div>} />,
    );
    await act(() => Promise.resolve());
    expect(container.querySelector("[aria-label]")?.childElementCount).toBeGreaterThan(0);
  });
});

describe("a preview of a widget that starts with the user's pick", () => {
  afterEach(cleanup);

  it.each([
    ["buildStatus", /Passing/, "Build status, fieldnote-web, feat/search: Passing, build 212"],
    ["headlines", /Ferry service/, "Top story: Ferry service adds late sailings for the holidays, Harbor Post"],
    ["rssFeed", /14/, "RSS feed, 14 new"],
    ["readLater", /6 ?saved/, "Read later, 6 saved"],
    ["latency", /24 ?ms/, "Latency, play.example.com, 24 ms"],
  ] as const)("%s shows one, and keeps nothing", async (kind, words, label) => {
    for (const size of ["S", "M", "L"] as const) {
      const { container, unmount } = render(<OnlineFace id={0} kind={kind} size={size} calendar={calendar} core={sampleOnlineCore} />);
      await act(() => Promise.resolve());
      expect(container.textContent, size).toMatch(words);
      expect(container.textContent, size).not.toMatch(/Pick a|Add a/);
      unmount();
    }
    render(
      <OnlineTile id={0} kind={kind} calendar={calendar} core={sampleOnlineCore} frame={({ label: name, children }) => <div aria-label={name}>{children}</div>} />,
    );
    await act(() => Promise.resolve());
    expect(screen.getByLabelText(label)).toBeTruthy();
    expect(window.localStorage).toHaveLength(0);
  });

  it("is only in the library: a real widget still asks", async () => {
    render(<OnlineFace id={7} kind="latency" size="M" calendar={calendar} core={quietOnlineCore} />);
    await act(() => Promise.resolve());
    expect(screen.getByRole("button", { name: "Add a server" })).toBeTruthy();
  });
});

describe("the made-up readings, at any time of day", () => {
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });
  const HOURS = [0, 2, 9, 14, 21, 23];

  it.each(HOURS)("has the sun up by day at %i:20", async (hour) => {
    vi.useFakeTimers({ now: new Date(2027, 2, 9, hour, 20), toFake: ["Date"] });
    const view = (await sampleOnlineCore.weather.read(0, 0)).value;
    expect(new Date(view?.hours[0]?.timeMs ?? 0).getHours()).toBe(hour);
    for (const one of view?.hours ?? []) {
      const clock = new Date(one.timeMs ?? 0).getHours();
      if (clock < 7 || clock > 16) expect(one.uv, String(clock)).toBe(0);
      if (one.symbol.startsWith("partlycloudy")) expect(one.symbol).toBe(`partlycloudy_${clock < 7 || clock > 16 ? "night" : "day"}`);
    }
    const best = view?.hours.reduce((most, one) => ((one.uv ?? 0) > (most.uv ?? 0) ? one : most));
    expect(new Date(best?.timeMs ?? 0).getHours()).toBe(12);
  });

  it.each(HOURS)("keeps today's events today, with one near now, at %i:20", async (hour) => {
    const now = new Date(2027, 2, 9, hour, 20).getTime();
    vi.useFakeTimers({ now, toFake: ["Date"] });
    const events = (await sampleOnlineCore.meetings.read())?.events ?? [];
    const from = new Date(2027, 2, 9).getTime();
    const today = events.filter((event) => (event.startMs ?? 0) < from + 86_400_000);
    expect(today).toHaveLength(3);
    for (const event of today) {
      expect(event.startMs).toBeGreaterThanOrEqual(from);
      expect(event.endMs).toBeLessThanOrEqual(from + 86_400_000);
    }
    // The timeline shows five hours, from two before now.
    expect(today.some((event) => (event.endMs ?? 0) > now && (event.startMs ?? 0) < now + 2 * 3_600_000)).toBe(true);
  });

  it("doesn't say that anything happened today", async () => {
    const { container } = render(<OnlineFace id={0} kind="onThisDay" size="L" calendar={calendar} core={sampleOnlineCore} />);
    await act(() => Promise.resolve());
    expect(container.textContent).toContain("Something that happened on this date");
    expect(container.textContent).not.toMatch(/Prohibition|London|Flight 19/);
  });
});
