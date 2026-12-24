import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AgendaView } from "../../ipc/bindings";
import { MonthWidget } from "../local/MonthWidget";
import { NextEventWidget } from "../NextEventWidget";
import { CLOCK_MOVED } from "../useMinute";
import { JoinTile, NextEventTile, TodayTile, WeekAgendaTile } from "./agendaTiles";
import type { MeetingsCore } from "./AgendaFrame";
import { calendarOld, calendarTold, calendarWait } from "./calendarState";
import type { OnlineCore } from "./core";
import { AGENDA_NOW as NOW, agenda } from "./fixtures/agenda";
import { JoinWidget } from "./JoinWidget";
import { TodayWidget } from "./TodayWidget";
import { WeekAgendaWidget } from "./WeekAgendaWidget";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const gb = { locale: "en-GB", hour12: false, firstDay: 1, firstWeek: 2 } as never;
const old = (more: Partial<AgendaView>): AgendaView => ({ ...agenda, updatedMs: NOW - 2 * HOUR, failed: true, nextMs: NOW + MINUTE, ...more });
const never = (more: Partial<AgendaView>): AgendaView => old({ updatedMs: 0, events: [], ...more });

describe("the calendar's state", () => {
  it.each([
    [old({ health: "offline" }), "No answer, 2 h old", "2 h old"],
    [old({ health: "refused" }), "No answer, 2 h old", "2 h old"],
    [old({ health: "limited" }), "On hold, 2 h old", "2 h old"],
    [old({ health: "missing" }), "Link stopped working", "Check link"],
    [old({ health: "offline", clockWrong: true }), "PC clock is wrong", "Check clock"],
    // The PC slept, and it is still to be read.
    [old({ health: "good", failed: false, nextMs: NOW - 1.75 * HOUR }), "2 h old", "2 h old"],
    // From before there was more than `failed`.
    [old({ health: null, nextMs: null, clockWrong: null }), "No answer, 2 h old", "2 h old"],
  ])("is told on the widget and on the tile", (view, widget, tile) => {
    expect(calendarOld(view, NOW)).toBe(widget);
    expect(calendarTold(view, NOW)?.short).toBe(tile);
  });

  it("is quiet while all is well, and about a short miss", () => {
    for (const view of [
      { ...agenda, updatedMs: NOW - 14 * MINUTE, health: "good" as const, nextMs: NOW + MINUTE },
      old({ updatedMs: NOW - 20 * MINUTE, health: "offline" }),
    ]) {
      expect(calendarOld(view, NOW)).toBeNull();
      expect(calendarTold(view, NOW)).toBeNull();
    }
    expect(calendarTold({ ...agenda, connected: false }, NOW)).toBeNull();
  });

  it.each([
    [never({ health: "waiting", failed: false }), "Reading the calendar", null],
    [never({ health: "offline" }), "Can’t reach your calendar. Trying again soon.", "No answer"],
    [never({ health: "offline", clockWrong: true }), "Set this PC’s clock right to reach your calendar.", "Check clock"],
    [never({ health: "refused" }), "The calendar’s server had a problem. Trying again soon.", "No answer"],
    [never({ health: "missing" }), "This calendar link stopped working. Paste it again.", "Check link"],
  ])("says why there is nothing yet", (view, widget, tile) => {
    expect(calendarWait(view)).toBe(widget);
    expect(calendarTold(view, NOW)?.short ?? null).toBe(tile);
  });
});

const coreOf = (view: AgendaView, read = vi.fn(() => Promise.resolve<AgendaView | null>(view))) => {
  const no = () => undefined;
  return {
    read,
    listen: () => Promise.resolve(no),
    connect: () => Promise.resolve("notLoaded" as const),
    paste: () => Promise.resolve(null),
    remove: () => Promise.resolve(),
    takeKeyboard: no,
    open: no,
  } satisfies MeetingsCore;
};

describe("every calendar widget and tile", () => {
  const faces = (["S", "M", "L"] as const).flatMap((size) => [
    ["Next event", size, (core: MeetingsCore) => <NextEventWidget size={size} calendar={gb} core={core} now={NOW} />] as const,
    ["Week agenda", size, (core: MeetingsCore) => <WeekAgendaWidget size={size} calendar={gb} core={core} now={NOW} />] as const,
    ["Today", size, (core: MeetingsCore) => <TodayWidget size={size} calendar={gb} core={core} now={NOW} />] as const,
    ["Join meeting", size, (core: MeetingsCore) => <JoinWidget size={size} calendar={gb} core={core} now={NOW} />] as const,
  ]);

  it.each(faces)("%s %s says that it is old", async (_, __, face) => {
    const { container } = render(face(coreOf(old({ health: "offline" }))));
    await act(async () => {
      await Promise.resolve();
    });
    // In sight, not only under the pointer.
    expect(container.textContent).toContain("No answer, 2 h old");
  });

  it.each(faces)("%s %s says that the link stopped working", async (_, __, face) => {
    render(face(coreOf(never({ health: "missing" }))));
    expect((await screen.findByRole("status")).textContent).toBe("This calendar link stopped working. Paste it again.");
    // And there is a place to.
    fireEvent.click(screen.getByRole("button", { name: /^Paste (calendar )?link$/ }));
    expect(await screen.findByLabelText("Secret iCal link")).toBeTruthy();
  });

  it.each([TodayTile, WeekAgendaTile, NextEventTile, JoinTile])("a tile says it, and Narrator hears it", async (Tile) => {
    const core = { meetings: coreOf(old({ health: "offline" })) } as unknown as OnlineCore;
    render(<Tile id={1} calendar={gb} core={core} now={NOW} frame={({ label, children }) => <div aria-label={label}>{children}</div>} />);
    expect(await screen.findByText("2 h old")).toBeTruthy();
    expect(screen.getByLabelText(/, no answer, 2 h old$/)).toBeTruthy();
  });

  it.each(["M", "L"] as const)("Month %s says it over its events", (size) => {
    render(<MonthWidget size={size} calendar={gb} core={{ takeKeyboard: () => undefined }} agenda={old({ health: "offline" })} now={NOW} />);
    expect(screen.getByText(/No answer, 2 h old$/)).toBeTruthy();
  });

  it.each(["M", "L"] as const)("Month %s asks for the link again", (size) => {
    render(<MonthWidget size={size} calendar={gb} core={{ takeKeyboard: () => undefined }} agenda={never({ health: "missing" })} now={NOW} />);
    expect(screen.getByRole("status").textContent).toBe("This calendar link stopped working. Paste it again.");
    expect(screen.getByRole("button", { name: "Paste calendar link" })).toBeTruthy();
  });

  it.each(["S", "M", "L"] as const)("Join %s still says there are no calls", async (size) => {
    render(<JoinWidget size={size} calendar={gb} core={coreOf(old({ health: "offline", events: [] }))} now={NOW} />);
    expect(await screen.findByText("No calls in the next seven days. No answer, 2 h old")).toBeTruthy();
  });

  it("asks again once the clock was put right", async () => {
    const read = vi.fn(() => Promise.resolve<AgendaView | null>(old({ health: "good", failed: false, clockWrong: true })));
    render(<NextEventWidget size="M" calendar={gb} core={coreOf(agenda, read)} now={NOW} />);
    expect(await screen.findByText("PC clock is wrong")).toBeTruthy();
    read.mockResolvedValue({ ...agenda, updatedMs: NOW });
    await act(async () => {
      window.dispatchEvent(new Event(CLOCK_MOVED));
      await Promise.resolve();
    });
    expect(read).toHaveBeenCalledTimes(2);
    expect(screen.queryByText("PC clock is wrong")).toBeNull();
  });

  it.each(["M", "L"] as const)("Month %s, alone on the desktop, sees by itself that the clock was put right (KD-112)", async (size) => {
    vi.useFakeTimers({ now: NOW });
    const read = vi.fn(() => Promise.resolve<AgendaView>(old({ health: "good", failed: false, clockWrong: true })));
    const no = () => undefined;
    const month = { read, listen: () => Promise.resolve(no), connect: () => Promise.resolve("notLoaded" as const), paste: () => Promise.resolve(null), remove: () => Promise.resolve() };
    render(<MonthWidget size={size} calendar={gb} core={{ takeKeyboard: no, month }} />);
    await act(() => vi.advanceTimersByTimeAsync(2 * MINUTE));
    expect(screen.getByText(/PC clock is wrong$/)).toBeTruthy();
    expect(read).toHaveBeenCalledOnce();
    vi.setSystemTime(NOW + 3 * HOUR);
    read.mockResolvedValue({ ...agenda, updatedMs: NOW + 3 * HOUR });
    await act(() => vi.advanceTimersByTimeAsync(MINUTE));
    expect(read).toHaveBeenCalledTimes(2);
    expect(screen.queryByText(/PC clock is wrong/)).toBeNull();
    // Gone, it leaves no timer behind.
    cleanup();
    expect(vi.getTimerCount()).toBe(0);
  });
});
