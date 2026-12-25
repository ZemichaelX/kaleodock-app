import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { runTogether } from "../../test/narrator";
import { HolidaysWidget } from "./HolidaysWidget";
import { QuickNoteWidget } from "./QuickNoteWidget";
import { StickyWidget } from "./StickyWidget";
import { TodosWidget } from "./TodosWidget";
import type { HolidayTable } from "./holidays";
import { comingHolidays, loadHolidays, regionChoices, regionName, regionOf } from "./holidays";
import { addItem, lineOf, newNote, noteStore, openNote, removeNote, retitle, tickItem, writeItem } from "./notes";
import { pruneLocal } from "./registry";
import { byWhen, stick, stickyStore } from "./stickies";
import type { Todo } from "./todos";
import { dueOf, forToday, kept, nextUp, shown, tick, todoStore, write } from "./todos";
import { DAY, MINUTE } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Saturday 5 December 2026, 09:41, wherever the tests run. */
const NOW = new Date(2026, 11, 5, 9, 41).getTime();
const todo = (id: number, over: Partial<Todo> = {}): Todo => ({ id, text: `Thing ${String(id)}`, due: null, doneAt: null, ...over });
const ids = (list: readonly { id: number }[]) => list.map(({ id }) => id);
const none = () => undefined;

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("to-dos", () => {
  it("know what is late, for today and for later", () => {
    expect(["2026-12-04", "2026-12-05", "2026-12-06", null].map((due) => dueOf(todo(1, { due }), NOW))).toEqual(["late", "today", "later", null]);
    const list = [todo(1, { due: "2026-12-09" }), todo(2), todo(3, { due: "2026-12-05" }), todo(4, { due: "2026-12-09", doneAt: NOW })];
    expect(ids(forToday(list, NOW))).toEqual([2, 3, 4]);
  });

  it("put what is due first next, oldest first", () => {
    const list = [todo(1), todo(2, { due: "2026-12-20" }), todo(3, { due: "2026-12-05" }), todo(4, { due: "2026-12-01" }), todo(5, { due: "2026-11-30" })];
    expect(nextUp(list, NOW)?.id).toBe(5);
    expect(nextUp(list.slice(0, 2), NOW)?.id).toBe(1);
    expect(nextUp([todo(1, { doneAt: NOW })], NOW)).toBeUndefined();
  });

  it("keep a ticked one until the day is over", () => {
    const list = tick([todo(1), todo(2)], 1, NOW);
    expect(list[0]?.doneAt).toBe(NOW);
    expect(kept(list, NOW + 14 * 60 * MINUTE)).toBe(list);
    expect(ids(kept(list, NOW + DAY))).toEqual([2]);
    expect(tick(list, 1, NOW)[0]?.doneAt).toBeNull();
  });

  it("keep a row in place in the minute it was ticked, then bring in the next", () => {
    const list = [todo(1), todo(2, { doneAt: NOW + 5_000 }), todo(3), todo(4)];
    expect(ids(shown(list, NOW, 3))).toEqual([1, 2, 3]);
    expect(ids(shown(list, NOW + MINUTE, 3))).toEqual([1, 3, 4]);
  });

  it("take words only, and never reuse an id in use", () => {
    expect(write([todo(4)], null, "   ", null, NOW)).toHaveLength(1);
    expect(write([todo(4)], null, " Tea ", "2026-12-06", NOW)[1]).toEqual({ id: 5, text: "Tea", due: "2026-12-06", doneAt: null });
    expect(write([todo(4)], 4, "Milk", null, NOW)[0]?.text).toBe("Milk");
  });

  it("survive one that can't be read", () => {
    expect(todoStore.read([todo(1), { id: 2 }, null])).toEqual([todo(1)]);
    expect(todoStore.read("no")).toBeNull();
  });

  it("are added, ticked and changed on the desktop", () => {
    const { container } = render(<TodosWidget size="L" calendar={calendar} takeKeyboard={none} />);
    const field = screen.getByLabelText("Add a to-do");
    fireEvent.change(field, { target: { value: "Water the plants" } });
    fireEvent.click(screen.getByRole("button", { name: "Due: No day" }));
    fireEvent.submit(field);
    expect(container.textContent).toContain("0 of 1 done");
    expect(within(screen.getByRole("listitem")).getByText("Today")).toBeTruthy();
    fireEvent.click(screen.getByRole("checkbox", { name: "Water the plants" }));
    expect(container.textContent).toContain("1 of 1 done");
    fireEvent.click(screen.getByRole("button", { name: "Change Water the plants" }));
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(container.textContent).toContain("No to-dos yet");
  });

  it("count as more what is still to do, not what is ticked", () => {
    const list = Array.from({ length: 9 }, (_, at) => todo(at + 1, at < 4 ? { doneAt: NOW - MINUTE } : {}));
    const { container } = render(<TodosWidget size="M" calendar={calendar} takeKeyboard={none} todos={list} now={NOW} />);
    expect(container.textContent).toContain("4 of 9 done");
    expect(container.textContent).toContain("+2 more");
  });

  it("say the year of a day in another year from 61 days on (KD-309)", () => {
    const january = new Date(2027, 0, 2, 9).getTime();
    render(<TodosWidget size="L" calendar={calendar} takeKeyboard={none} todos={[todo(1, { due: "2028-01-01" }), todo(2, { due: "2027-11-20" })]} now={january} />);
    fireEvent.click(screen.getByText("All"));
    expect(screen.getByText("1 Jan 2028")).toBeTruthy();
    expect(screen.getByText("20 Nov")).toBeTruthy();
  });

  it("run in the direction they are written in", () => {
    const { container } = render(<TodosWidget size="S" calendar={calendar} takeKeyboard={none} todos={[todo(1, { text: "شراء الحليب" })]} now={NOW} />);
    expect(container.textContent).toContain("Next: شراء الحليب");
    expect(container.querySelector('[dir="auto"]')?.textContent).toBe("شراء الحليب");
  });

  it("are one list in every widget, and stay when a widget is removed", async () => {
    const first = render(<TodosWidget size="L" calendar={calendar} takeKeyboard={none} />);
    const other = render(<TodosWidget size="S" calendar={calendar} takeKeyboard={none} />);
    const field = first.getByLabelText("Add a to-do");
    fireEvent.change(field, { target: { value: "Tea" } });
    fireEvent.submit(field);
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(other.container.textContent).toContain("Next: Tea");
    expect(first.getByRole("listitem", { name: "Tea" })).toBeTruthy();
    expect(runTogether(first.container)).toEqual([]);
    pruneLocal([]);
    expect(window.localStorage.getItem("kd.todos.0")).toContain("Tea");
  });
});

describe("notes", () => {
  const fresh = noteStore.fresh();

  it("keep the old note when a new one starts", () => {
    const written = retitle(fresh, "Filters", NOW);
    const two = newNote(written);
    expect(two.map(lineOf)).toEqual(["", "Filters"]);
    // One clean note is enough, and it goes when another is opened.
    expect(newNote(two)).toBe(two);
    expect(openNote(two, 1).map(lineOf)).toEqual(["Filters"]);
    expect(removeNote(written, 1).map(lineOf)).toEqual([""]);
  });

  it("have a list to tick, change and empty", () => {
    const list = addItem(addItem(fresh, "Cable", NOW), "Tripod", NOW);
    expect(tickItem(list, 2, NOW)[0]?.items.map(({ done }) => done)).toEqual([false, true]);
    expect(writeItem(list, 1, "Long cable", NOW)[0]?.items[0]?.text).toBe("Long cable");
    expect(writeItem(list, 1, " ", NOW)[0]?.items).toHaveLength(1);
    expect(list.map(lineOf)).toEqual(["Cable"]);
  });

  it("are saved as they are typed", () => {
    const keyboard = vi.fn();
    const { container } = render(<QuickNoteWidget size="S" calendar={calendar} takeKeyboard={keyboard} />);
    const field = screen.getByLabelText("Write a note");
    fireEvent.focus(field);
    expect(keyboard).toHaveBeenCalled();
    fireEvent.change(field, { target: { value: "Ask about filters" } });
    expect(window.localStorage.getItem("kd.notes.0")).toContain("Ask about filters");
    expect(container.textContent).toContain("Edited 09:41");
  });

  it("can be found again from the title", () => {
    render(<QuickNoteWidget size="S" calendar={calendar} takeKeyboard={none} />);
    fireEvent.change(screen.getByLabelText("Write a note"), { target: { value: "First" } });
    fireEvent.click(screen.getByRole("button", { name: "Note. Show all notes" }));
    fireEvent.click(screen.getByRole("button", { name: "New note" }));
    expect(screen.getByLabelText<HTMLTextAreaElement>("Write a note").value).toBe("");
    fireEvent.click(screen.getByRole("button", { name: "Note. Show all notes" }));
    fireEvent.click(screen.getByRole("button", { name: "First" }));
    expect(screen.getByLabelText<HTMLTextAreaElement>("Write a note").value).toBe("First");
  });

  it("add a line on Enter and drop an emptied one", () => {
    render(<QuickNoteWidget size="L" calendar={calendar} takeKeyboard={none} />);
    const add = screen.getByLabelText("Add an item");
    fireEvent.change(add, { target: { value: "Cable" } });
    fireEvent.keyDown(add, { key: "Enter" });
    const line = screen.getByLabelText("Change Cable");
    fireEvent.change(line, { target: { value: "" } });
    fireEvent.blur(line);
    expect(screen.queryByLabelText("Change Cable")).toBeNull();
  });
});

describe("sticky notes", () => {
  it("say their day", () => {
    const say = (due: string | null) => byWhen({ id: 1, text: "", due }, "en-GB", NOW);
    expect([say(null), say("2026-12-05"), say("2026-12-06"), say("2026-12-07"), say("2026-12-12"), say("2026-12-01"), say("soon")]).toEqual([
      null,
      "Today",
      "Tomorrow",
      "Monday",
      "Due 12 Dec",
      "Was due 1 Dec",
      null,
    ]);
  });

  it("say the year of a day in another year from 61 days on (KD-309)", () => {
    const say = (due: string) => byWhen({ id: 1, text: "", due }, "en-GB", new Date(2027, 0, 2, 9).getTime());
    expect([say("2028-01-01"), say("2027-11-20"), say("2026-12-03"), say("2026-11-02")]).toEqual(["Due 1 Jan 2028", "Due 20 Nov", "Was due 3 Dec", "Was due 2 Nov 2026"]);
  });

  it("are at most four", () => {
    let list = stickyStore.fresh();
    for (const text of ["a", "b", "c", "d", "e"]) list = stick(list, null, text, null);
    expect(list.map(({ text }) => text)).toEqual(["a", "b", "c", "d"]);
    render(<StickyWidget id={1} size="L" calendar={calendar} takeKeyboard={none} notes={list} />);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "New sticky note" }).disabled).toBe(true);
  });

  it("are big when short, over two lines too", () => {
    // Looked at by scripts/readable.mjs as well: the tails of the last line.
    const { container } = render(<StickyWidget id={1} size="S" calendar={calendar} takeKeyboard={none} notes={[{ id: 1, text: "Épinards, renew the passport", due: "2028-01-01" }]} />);
    expect(container.querySelector(".kl-sticky-big")?.textContent).toBe("Épinards, renew the passport");
  });

  it("are written, changed and thrown away", () => {
    render(<StickyWidget id={1} size="S" calendar={calendar} takeKeyboard={none} />);
    fireEvent.click(screen.getByRole("button", { name: "Write a note" }));
    const field = screen.getByLabelText("Write a note");
    fireEvent.change(field, { target: { value: "Pick up the prints" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    fireEvent.click(screen.getByRole("button", { name: /Pick up the prints\. Pinned to desktop/ }));
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(screen.getByRole("button", { name: "Write a note" })).toBeTruthy();
  });
});

describe("holidays", () => {
  const load = async () => {
    vi.useRealTimers();
    return loadHolidays();
  };
  const next = (table: HolidayTable, region: string, from: Date, count: number) =>
    comingHolidays(table, region, from.getTime(), count).map(({ name, at }) => `${name} ${String(new Date(at).getMonth() + 1)}/${String(new Date(at).getDate())}`);

  it("come in order, over the turn of the year", async () => {
    const table = await load();
    expect(next(table, "US", new Date(NOW), 4)).toEqual(["Christmas Day 12/25", "New Year's Day 1/1", "Martin Luther King Jr. Day 1/18", "Presidents' Day 2/15"]);
    expect(next(table, "GB", new Date(2027, 2, 1), 2)).toEqual(["Good Friday 3/26", "Easter Monday 3/29"]);
    expect(next(table, "DE", new Date(2026, 4, 25, 23), 1)).toEqual(["Pentecost Monday 5/25"]);
    expect(next(table, "HK", new Date(2027, 2, 1), 1)).toEqual(["Good Friday 3/26"]);
  });

  it("tell a holiday of several days once, and a day off before the day itself", async () => {
    const table = await load();
    expect(next(table, "TR", new Date(2027, 4, 1), 3)).toEqual(["Labour and Solidarity Day 5/1", "Eid al-Adha 5/16", "Commemoration of Atatürk, Youth and Sports Day 5/19"]);
    expect(next(table, "US", new Date(2027, 11, 1), 3)).toEqual(["Christmas Day (observed) 12/24", "Christmas Day 12/25", "New Year's Day (observed) 12/31"]);
  });

  it("are all real days, in every region", async () => {
    const table = await load();
    const years = table.last - table.first + 1;
    for (const [region, rows] of Object.entries(table.regions)) {
      expect(regionName(region)).not.toBe(region);
      for (const [name, dates] of rows) {
        const parts = dates.split(",");
        expect([1, years], `${region} ${name}`).toContain(parts.length);
        for (const day of parts.flatMap((part) => part.split("/")).filter((part) => part !== "")) {
          expect(day, `${region} ${name}`).toMatch(/^(0[1-9]|1[0-2])(0[1-9]|[12]\d|3[01])$/);
        }
      }
    }
    expect(Object.keys(table.regions).length).toBeGreaterThan(200);
  });

  it("end without a list, or after it", async () => {
    const table = await load();
    expect(comingHolidays(table, "ZZ", NOW, 4)).toEqual([]);
    expect(comingHolidays(table, "US", new Date(table.last + 1, 0, 1).getTime(), 4)).toEqual([]);
  });

  it("take the region from the Windows format", () => {
    expect([regionOf("en-US"), regionOf("de"), regionOf("not a locale")]).toEqual(["US", "DE", null]);
  });

  it("are spelled as people there spell them", async () => {
    const table = await load();
    const named = (region: string) => (table.regions[region] ?? []).map(([name]) => name).find((name) => /^Labou?r/.test(name));
    expect(["US", "PR", "GU", "VI", "AS", "MP", "CA"].map(named)).toEqual([...Array.from({ length: 6 }, () => "Labor Day"), "Labour Day"]);
  });

  it("find a region by name, or by its letters", async () => {
    const table = await load();
    expect(regionChoices(table, "united k")[0]?.value).toBe("GB");
    expect(regionChoices(table, "de")[0]?.value).toBe("DK");
    expect(regionChoices(table, "de").map(({ value }) => value)).toContain("DE");
  });

  it("follow Windows until another region is picked, and back", async () => {
    const table = await load();
    const { container } = render(<HolidaysWidget id={1} size="L" calendar={calendar} takeKeyboard={none} table={table} now={NOW} />);
    expect(container.textContent).toContain("Region from your Windows settings");
    const pick = async (name: string) => {
      fireEvent.click(screen.getByRole("button", { name: /^Change region, (United Kingdom|Portugal)$/ }));
      fireEvent.change(screen.getByRole("textbox"), { target: { value: name } });
      fireEvent.click(await screen.findByRole("button", { name: new RegExp(name) }));
    };
    await pick("Portugal");
    expect(container.textContent).toContain("Region picked by you");
    await pick("United Kingdom");
    expect(container.textContent).toContain("Region from your Windows settings");
  });
});
