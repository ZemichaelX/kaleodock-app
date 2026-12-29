import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AgendaView, CalendarView } from "../../ipc/bindings";
import { eventsOf } from "../agenda";
import type { AgendaEvent } from "../agenda";
import { callOf, canJoin, countOf, dayWords, firstHour, initials, timeline, weekAhead } from "./agendaDays";
import type { MeetingsCore } from "./AgendaFrame";
import { AGENDA_NOW as NOW, CALL, agenda, at } from "./fixtures/agenda";
import { JoinWidget } from "./JoinWidget";
import { TodayWidget } from "./TodayWidget";
import { WeekAgendaWidget } from "./WeekAgendaWidget";

const gb: CalendarView = { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false };
const events = eventsOf(agenda);
const event = (title: string, startMs: number, endMs: number, more: Partial<AgendaEvent> = {}): AgendaEvent => ({
  title,
  startMs,
  endMs,
  allDay: false,
  location: null,
  notes: null,
  link: null,
  guests: [],
  ...more,
});

function meetings(view: AgendaView = agenda) {
  return {
    read: vi.fn(() => Promise.resolve(view)),
    listen: vi.fn(() => Promise.resolve(() => undefined)),
    connect: vi.fn(() => Promise.resolve("connected" as const)),
    paste: vi.fn(() => Promise.resolve(null)),
    remove: vi.fn(() => Promise.resolve()),
    takeKeyboard: vi.fn(),
    open: vi.fn<(link: string) => void>(),
  } satisfies MeetingsCore;
}

async function show(face: React.ReactElement) {
  await act(async () => {
    render(face);
    await Promise.resolve();
  });
}

afterEach(cleanup);

describe("the days", () => {
  it("lists today and six more, without what is over", () => {
    const week = weekAhead(events, NOW);
    expect(week.map((day) => day.events.length)).toEqual([2, 1, 2, 1, 1, 1, 1]);
    expect(countOf(week)).toBe(9);
    const trip = event("Trip", at(1, 0), at(4, 0), { allDay: true });
    expect(countOf(weekAhead([trip], NOW))).toBe(1);
  });

  it("puts events at the same time side by side", () => {
    const blocks = timeline(
      [event("A", at(0, 9), at(0, 11)), event("B", at(0, 10), at(0, 12)), event("C", at(0, 11), at(0, 11, 5)), event("D", at(0, 13), at(0, 14))],
      NOW,
    );
    expect(blocks.map(({ event: { title }, lane, lanes }) => [title, lane, lanes])).toEqual([
      ["A", 0, 2],
      ["B", 1, 2],
      ["C", 0, 2],
      ["D", 0, 1],
    ]);
  });

  it("cuts an event at midnight, and keeps the shortest one readable", () => {
    const [night, late] = timeline([event("Night", at(-1, 22), at(0, 2)), event("Late", at(0, 23, 59), at(1, 3))], NOW);
    expect([night?.from, night?.to]).toEqual([0, 2]);
    expect(late?.to).toBe(24);
    expect((late?.to ?? 0) - (late?.from ?? 0)).toBeCloseTo(0.4);
  });

  it("starts two hours before now, within the day", () => {
    expect([at(0, 1), at(0, 12), at(0, 23)].map(firstHour)).toEqual([0, 10, 20]);
  });

  it("picks the call that is on, and one about to start before it", () => {
    expect(callOf(events, NOW)?.title).toBe("Call with Alex Morgan");
    expect(callOf(events, at(0, 22))?.title).toBe("Sprint planning");
    const next = event("Next", at(0, 21, 30), at(0, 22), { link: CALL });
    expect(callOf([...events, next], at(0, 21, 26))?.title).toBe("Next");
    expect(callOf([...events, next], at(0, 21, 20))?.title).toBe("Call with Alex Morgan");
    expect(callOf([event("Brunch", at(1, 9), at(1, 10))], NOW)).toBeNull();
  });

  it("lets one join from 15 minutes before", () => {
    const call = event("Call", at(0, 21), at(0, 22), { link: CALL });
    expect([at(0, 20, 44), at(0, 20, 45), at(0, 21, 59), at(0, 22)].map((now) => canJoin(call, now))).toEqual([false, true, true, false]);
  });

  it("writes days the way of the region", () => {
    const words = dayWords("en-GB");
    expect(words.range(at(0, 0), at(6, 0))).toBe("22 to 28 Dec");
    expect(words.range(at(7, 0), at(13, 0))).toBe("29 Dec to 4 Jan");
    expect(dayWords("en-US").range(at(0, 0), at(6, 0))).toBe("Dec 22 to 28");
    expect(words.day(at(0, 0))).toBe("Tue 22");
  });

  it("fits a day in a narrow cell in every region", () => {
    const cells = (locale: string) => [0, 1].map((day) => dayWords(locale).cell(at(day, 12)));
    expect(cells("en-GB")).toEqual(["Tue 22", "Wed 23"]);
    expect(cells("de-DE")).toEqual(["Di 22", "Mi 23"]);
    expect(cells("ar-EG")).toEqual(["ث ٢٢", "ر ٢٣"]);
    expect(cells("fa-IR")).toEqual(["س ۱", "چ ۲"]);
    expect(cells("vi-VN")).toEqual(["T3 22", "T4 23"]);
    // No English "T" and "W" for Urdu's days.
    expect(cells("ur-PK")).toEqual(["م 22", "ب 23"]);
    expect(cells("ja-JP")).toEqual(["火 22", "水 23"]);
  });

  it("counts in the region's own calendar throughout", () => {
    const words = dayWords("fa-IR");
    // 22 December is 1 Dey; the 18th is still in Azar, so that range names both.
    expect(words.number(at(0, 12))).toBe("۱");
    expect(words.range(at(0, 0), at(6, 0))).toBe("۱ to ۷ دی");
    expect(words.range(at(-4, 0), at(2, 0))).toBe("۲۷ آذر to ۳ دی");
  });

  it("shortens a name", () => {
    expect(["Alex Morgan", "daniel.park", "Cher", "Ana de la Cruz", "", "😀 b"].map(initials)).toEqual(["AM", "DP", "C", "AC", "", "😀B"]);
  });
});

describe("the widgets", () => {
  it("shows today's evening and joins its call", async () => {
    const core = meetings();
    await show(<TodayWidget size="L" calendar={gb} core={core} now={NOW} />);
    expect(screen.getByText("22 December")).toBeTruthy();
    expect(screen.getByText("3 events")).toBeTruthy();
    expect(screen.getByText("19:00 to 20:00")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Join Call with Alex Morgan" }));
    expect(core.open).toHaveBeenCalledWith(CALL);
  });

  it("shows S and M of today", async () => {
    await show(<TodayWidget size="S" calendar={gb} core={meetings()} now={NOW} />);
    expect(screen.getByText("Now, until 22:00")).toBeTruthy();
    cleanup();
    await show(<TodayWidget size="M" calendar={gb} core={meetings()} now={NOW} />);
    expect(screen.getByText("22:15 to 23:00")).toBeTruthy();
    cleanup();
    await show(<TodayWidget size="S" calendar={gb} core={meetings()} now={at(0, 23, 30)} />);
    expect(screen.getByText("Nothing else today")).toBeTruthy();
  });

  it("shows the week", async () => {
    await show(<WeekAgendaWidget size="S" calendar={gb} core={meetings()} now={NOW} />);
    expect(screen.getByText("Wed, 11:00")).toBeTruthy();
    cleanup();
    await show(<WeekAgendaWidget size="M" calendar={gb} core={meetings()} now={NOW} />);
    expect(screen.getByText("9 events")).toBeTruthy();
    expect(screen.getByText("Fri, 14:00")).toBeTruthy();
    cleanup();
    await show(<WeekAgendaWidget size="L" calendar={gb} core={meetings()} now={at(3, 9)} />);
    expect(screen.getByText("All day")).toBeTruthy();
    expect(screen.getAllByText("Free")).toHaveLength(3);
  });

  it("shows the call, who is asked, and what they answered", async () => {
    const core = meetings();
    await show(<JoinWidget size="L" calendar={gb} core={core} now={NOW} />);
    expect(screen.getByText("21:00 to 22:00, started 27 min ago")).toBeTruthy();
    expect(screen.getByText("Coming")).toBeTruthy();
    expect(screen.getByText("Maybe")).toBeTruthy();
    expect(screen.getAllByRole("listitem").map((guest) => guest.getAttribute("aria-label"))).toEqual(["Alex Morgan, coming", "Sarah Chen, maybe"]);
    fireEvent.click(screen.getByRole("button", { name: "Join Call with Alex Morgan" }));
    expect(core.open).toHaveBeenCalledWith(CALL);
    cleanup();
    await show(<JoinWidget size="S" calendar={gb} core={core} now={at(0, 20, 50)} />);
    expect(screen.getByText("21:00, in 10 min")).toBeTruthy();
    cleanup();
    await show(<JoinWidget size="M" calendar={gb} core={meetings({ ...agenda, updatedMs: at(3, 9), nextMs: at(3, 9, 15) })} now={at(3, 9)} />);
    expect(screen.getByText("No calls in the next seven days")).toBeTruthy();
  });

  it("asks for a calendar, and opens the link's form from there and from the heading", async () => {
    const core = meetings({ ...agenda, connected: false, events: [] });
    await show(<WeekAgendaWidget size="M" calendar={gb} core={core} now={NOW} />);
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Paste calendar link" }));
      await Promise.resolve();
    });
    expect(core.paste).toHaveBeenCalled();
    expect(screen.getByRole("textbox")).toBeTruthy();
    cleanup();
    await show(<JoinWidget size="M" calendar={gb} core={meetings()} now={NOW} />);
    fireEvent.click(screen.getByRole("button", { name: "Join meeting. Change the calendar link" }));
    expect(screen.getByRole("textbox")).toBeTruthy();
  });

  it("says when a removed calendar's link will come back", async () => {
    await show(<WeekAgendaWidget size="M" calendar={gb} core={meetings({ ...agenda, connected: false, events: [], linkLeft: "returns" })} now={NOW} />);
    expect(screen.getByRole("status").textContent).toMatch(/comes back at the next start/);
  });

  it("says when the calendar was never read", async () => {
    await show(<TodayWidget size="M" calendar={gb} core={meetings({ ...agenda, updatedMs: 0, failed: true, health: "offline", events: [] })} now={NOW} />);
    expect(screen.getByText("Can’t reach your calendar. Trying again soon.")).toBeTruthy();
  });

  it("lets a title in Arabic run its own way, and says all of a long one", async () => {
    const title = "اجتماع مراجعة التصميم مع فريق المنتج";
    const [, call] = agenda.events;
    const core = meetings({ ...agenda, events: [{ ...call, title } as (typeof agenda.events)[number]] });
    for (const size of ["S", "M", "L"] as const) {
      await show(<JoinWidget size={size} calendar={gb} core={core} now={NOW} />);
      const shown = screen.getByText(title);
      expect([shown.dir, shown.title]).toEqual(["auto", title]);
      cleanup();
    }
  });
});
