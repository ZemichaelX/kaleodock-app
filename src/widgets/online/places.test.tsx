import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, LatencyFound, WidgetSize } from "../../ipc/bindings";
import type { Reading } from "./core";
import { PLACES_NOW as NOW, history, line } from "./fixtures/places";
import { dayOf, yearWord } from "./history";
import type { HistoryDay } from "./history";
import { load, save } from "./keep";
import { figure, isServer, lineOf, quality } from "./latency";
import type { LatencyTrend } from "./latency";
import { quietOnlineCore } from "./quiet";
import { OnlineFace } from "./registry";
import { OnlineTile } from "./tiles";

const ID = 5;
const HOST = "play.example.com";
const SIZES: WidgetSize[] = ["S", "M", "L"];
const calendar = { locale: "en-GB", hour12: false } as CalendarView;
const later = <T,>(reading: Reading<T>): Reading<T> => ({ ...reading, nextMs: Date.now() + 3_600_000 });

function fake({
  trend = line,
  day = history,
  found = { result: "notFound" },
}: { trend?: Reading<LatencyTrend>; day?: Reading<HistoryDay>; found?: LatencyFound } = {}) {
  return {
    ...quietOnlineCore,
    takeKeyboard: vi.fn(),
    latency: {
      trend: vi.fn<(host: string) => Promise<Reading<LatencyTrend>>>(() => Promise.resolve(later(trend))),
      find: vi.fn<(address: string) => Promise<LatencyFound>>(() => Promise.resolve(found)),
      backOnline: vi.fn(() => Promise.resolve()),
    },
    history: {
      day: vi.fn<(month: number, day: number, midnight: number) => Promise<Reading<HistoryDay>>>(() => Promise.resolve(later(day))),
      open: vi.fn<(url: string) => void>(),
      backOnline: vi.fn(() => Promise.resolve()),
    },
  };
}

async function show(kind: "latency" | "onThisDay", size: WidgetSize | "Dock", core = fake(), now = NOW) {
  await act(async () => {
    render(
      size === "Dock" ? (
        <OnlineTile
          id={ID}
          kind={kind}
          calendar={calendar}
          core={core}
          now={now}
          frame={({ label, onPress, children }) => (
            <button aria-label={label} onClick={onPress}>
              {children}
            </button>
          )}
        />
      ) : (
        <OnlineFace id={ID} kind={kind} size={size} calendar={calendar} core={core} now={now} />
      ),
    );
    await Promise.resolve();
  });
  return core;
}

const paste = async (text: string) => {
  fireEvent.change(screen.getByRole("textbox"), { target: { value: text } });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await Promise.resolve();
  });
};

beforeEach(() => {
  window.localStorage.clear();
});
afterEach(cleanup);

describe("the line", () => {
  const samples = (...ms: (number | null)[]) => ms.map((one, at) => ({ at, ms: one }));

  it("works out jitter and loss", () => {
    expect(lineOf(samples(20, 30, null, 26))).toEqual({ now: 26, jitter: 7, loss: 25, slowest: 30, answers: [20, 30, 26] });
    expect(lineOf(samples(20, null)).now).toBeNull();
    expect(lineOf([])).toEqual({ now: null, jitter: null, loss: 0, slowest: null, answers: [] });
  });

  it("names it by the usual answer and by what is lost", () => {
    const word = (...ms: (number | null)[]) => quality(lineOf(samples(...ms))).word;
    expect(word(24, 24, 900)).toBe("Good");
    expect(word(90, 90, 24)).toBe("Fair");
    expect(word(200)).toBe("Poor");
    expect(word(20, null, 20, 20)).toBe("Poor");
    expect(word(null, null)).toBe("No answer");
  });

  it("writes figures and years", () => {
    expect([null, 0, 24].map(figure)).toEqual(["–", "<1", "24"]);
    expect([1933, -63].map(yearWord)).toEqual(["1933", "63\u00a0BC"]);
  });
});

describe("Latency", () => {
  it("asks nothing until there is a server", async () => {
    const core = await show("latency", "M");
    expect(core.latency.trend).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Add a server" })).toBeTruthy();
  });

  it("follows a server that answers", async () => {
    const core = await show("latency", "M", fake({ found: { result: "host", host: HOST } }));
    fireEvent.click(screen.getByRole("button", { name: "Add a server" }));
    await paste(`https://${HOST}:25565/`);
    expect(core.latency.find).toHaveBeenCalledWith(`https://${HOST}:25565/`);
    expect(load(ID, isServer)).toEqual({ host: HOST });
    expect(core.latency.trend).toHaveBeenCalledWith(HOST);
    expect(screen.getByText("Jitter 2 ms")).toBeTruthy();
    expect(screen.getByText("Good")).toBeTruthy();
  });

  it("says why it can't, and keeps what there was", async () => {
    save(ID, { host: HOST });
    for (const [found, words] of [
      ["silent", "It doesn't answer pings. Try another."],
      ["notFound", "No server has that name."],
      ["noAddress", "That is not a server's address."],
      ["offline", "This PC is offline."],
    ] as const) {
      await show("latency", "L", fake({ found: { result: found } }));
      fireEvent.click(screen.getByRole("button", { name: `Latency, ${HOST}. Change the server` }));
      await paste("somewhere");
      expect(screen.getByText(words)).toBeTruthy();
      expect(load(ID, isServer)).toEqual({ host: HOST });
      cleanup();
    }
  });

  it("shows the network at L, and says when there is none", async () => {
    save(ID, { host: HOST });
    await show("latency", "L");
    expect(screen.getByText("Studio 5G")).toBeTruthy();
    expect(screen.getByText("31 ms")).toBeTruthy();
    cleanup();
    await show("latency", "S", fake({ trend: { ...line, health: "offline", updatedMs: NOW - 2 * 3_600_000 } }));
    expect(screen.getByText("No answer, 2 h old")).toBeTruthy();
    cleanup();
    await show("latency", "M", fake({ trend: { ...line, health: "refused", value: null } }));
    expect(screen.getByText(`${HOST} not found. Trying again soon.`)).toBeTruthy();
  });

  it("has a tile that follows the widget", async () => {
    save(ID, { host: HOST });
    await show("latency", "Dock");
    expect(screen.getByRole("button", { name: `Latency, ${HOST}, 24 ms` })).toBeTruthy();
  });
});

describe("On this day", () => {
  it("asks about today, and opens an article", async () => {
    const core = await show("onThisDay", "L");
    expect(core.history.day).toHaveBeenCalledWith(12, 5, new Date(2026, 11, 5).getTime());
    expect(screen.getByText("5 December")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /^1933: / }));
    expect(core.history.open).toHaveBeenCalledWith("https://en.wikipedia.org/wiki/Prohibition_in_the_United_States");
    fireEvent.click(screen.getByRole("button", { name: /^On this day/ }));
    expect(core.history.open).toHaveBeenCalledWith("https://en.wikipedia.org/wiki/December_5");
  });

  it("credits Wikipedia at every size", async () => {
    for (const size of [...SIZES, "Dock" as const]) {
      await show("onThisDay", size);
      expect(screen.getAllByRole("button", { name: /1933: .* From Wikipedia, CC BY-SA 4\.0/ })).toHaveLength(1);
      cleanup();
    }
  });

  it("says what is wrong", async () => {
    await show("onThisDay", "M", fake({ day: { ...history, value: null, health: "offline" } }));
    expect(screen.getByText("Can’t reach Wikipedia. Trying again soon.")).toBeTruthy();
    cleanup();
    await show("onThisDay", "M", fake({ day: { ...history, value: { month: 12, day: 5, events: [] } } }));
    expect(screen.getByText("Nothing on Wikipedia's list for today.")).toBeTruthy();
  });

  it("shows another day's list with its date only, and why there is no newer one", async () => {
    const list = { month: 12, day: 4, events: history.value?.events ?? [] };
    const core = await show("onThisDay", "S", fake({ day: { ...history, value: list } }));
    expect(screen.getByText("4 December")).toBeTruthy();
    expect(screen.queryByText("On this day")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /^On this day/ }));
    expect(core.history.open).toHaveBeenCalledWith("https://en.wikipedia.org/wiki/December_4");
    cleanup();
    await show("onThisDay", "M", fake({ day: { ...history, value: list } }));
    expect(screen.getByText("4 December")).toBeTruthy();
    cleanup();
    await show("onThisDay", "L", fake({ day: { ...history, value: list, health: "changed" } }));
    expect(screen.getByText("4 December, update due")).toBeTruthy();
    cleanup();
    await show("onThisDay", "Dock", fake({ day: { ...history, value: list } }));
    expect(screen.getByText("4 Dec 1933")).toBeTruthy();
    expect(screen.getByRole("button", { name: /^4 Dec in 1933/ })).toBeTruthy();
  });

  it("knows that the last of December was last year's", () => {
    const now = new Date(2027, 0, 1, 1).getTime();
    expect(dayOf({ month: 12, day: 31 }, now)).toEqual({ at: new Date(2026, 11, 31).getTime(), today: false });
    expect(dayOf({ month: 1, day: 1 }, now)).toEqual({ at: now, today: true });
  });
});
