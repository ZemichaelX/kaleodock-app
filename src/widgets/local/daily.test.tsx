import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AgendaView, CalendarView } from "../../ipc/bindings";
import type { LocalCore, MonthCore } from "./core";
import { dayShown, loadQuotes, loadWords, nextTurn, placeFor, shortQuote } from "./daily";
import type { Quote, Word } from "./daily";
import { MonthWidget } from "./MonthWidget";
import { busyDays, comingEvents, dayLine, eventsIn, eventsOn, monthStart, whenText } from "./month";
import type { MonthEvent } from "./month";
import { QuoteWidget } from "./QuoteWidget";
import { LocalTile } from "./tiles";
import { DAY, HOUR } from "./when";
import { WordWidget } from "./WordWidget";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Local time in December 2026; Saturday the 5th is today. */
const at = (date: number, hour = 0, minute = 0, month = 11) => new Date(2026, month, date, hour, minute).getTime();
const NOW = at(5, 12);

const text = () => document.body.textContent;
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole("button", { name }));
};
const pass = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
const frame = ({ label, children }: { label: string; children: ReactNode }) => <div aria-label={label}>{children}</div>;
const labels = () => [...document.querySelectorAll("[aria-label]")].map((tile) => tile.getAttribute("aria-label"));

function coreWith(more: Partial<LocalCore> = {}): LocalCore {
  return { takeKeyboard: vi.fn(), searchCities: () => Promise.resolve([]), copyText: () => Promise.resolve(), ...more };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("a day of the lists", () => {
  it("turns at 06:00", () => {
    expect(dayShown(at(5, 5, 59))).toBe(at(4));
    expect(dayShown(at(5, 6))).toBe(at(5));
    expect(nextTurn(at(5, 5, 59))).toBe(at(5, 6));
    expect(nextTurn(at(5, 6))).toBe(at(6, 6));
    expect(placeFor(at(5, 6), 366)).toBe((placeFor(at(5, 5), 366) + 1) % 366);
  });

  it("shows every entry once in a year, a leap year too", () => {
    const places = Array.from({ length: 366 }, (_, day) => placeFor(new Date(2028, 0, 1 + day, 12).getTime(), 366));
    expect(new Set(places).size).toBe(366);
  });

  it("stays in the list however many are skipped", () => {
    for (const skipped of [0, 1, 365, 366, 9999]) {
      const place = placeFor(NOW, 366, skipped);
      expect(place).toBeGreaterThanOrEqual(0);
      expect(place).toBeLessThan(366);
    }
    expect(placeFor(new Date(1960, 5, 1, 12).getTime(), 366)).toBeGreaterThanOrEqual(0);
  });

  it("gives the dock a quote's first clause when it is short", () => {
    expect(shortQuote("Begin at once, and count each day.")).toBe("Begin at once");
    expect(shortQuote("Nothing great is made at once.")).toBe("Nothing great is made at once.");
  });
});

describe("the lists", () => {
  it("has a year of quotes, each with its author and work", async () => {
    const quotes = await loadQuotes();
    expect(quotes).toHaveLength(366);
    expect(new Set(quotes.map((quote) => quote.text)).size).toBe(366);
    for (const [index, quote] of quotes.entries()) {
      expect(quote.author, quote.text).not.toBe("");
      expect(quote.work, quote.text).not.toBe("");
      expect(quote.text).not.toMatch(/[—!]/);
      expect(quote.text.length, quote.text).toBeLessThanOrEqual(131);
      // Not the same voice two days running, the last day into the first too.
      expect(quote.author, quote.text).not.toBe(quotes[(index + 1) % quotes.length]?.author);
    }
  });

  it("has a year of words, each with all its parts", async () => {
    const words = await loadWords();
    expect(words).toHaveLength(366);
    expect(new Set(words.map((word) => word.word)).size).toBe(366);
    for (const word of words) {
      expect(["noun", "verb", "adjective", "adverb"], word.word).toContain(word.part);
      // The loud part is in capitals.
      expect(word.said, word.word).toMatch(/[A-Z]/);
      for (const part of [word.said, word.meaning, word.sentence, word.origin]) {
        expect(part, word.word).not.toBe("");
        expect(part, word.word).not.toMatch(/[—!]/);
      }
    }
  });
});

describe("Quote of the day", () => {
  const list: Quote[] = ["One.", "Two.", "Three."].map((line) => ({ text: line, author: "Seneca", work: "On Anger" }));
  const first = list[placeFor(NOW, 3)]?.text ?? "";
  const second = list[placeFor(NOW, 3, 1)]?.text ?? "";
  const show = (now = NOW, copyText = () => Promise.resolve()) => render(<QuoteWidget id={1} size="L" calendar={calendar} core={{ copyText }} quotes={list} now={now} />);

  it("says where it is from and when the next one comes", () => {
    show();
    expect(text()).toContain(first);
    expect(text()).toContain("Seneca, On Anger");
    expect(text()).toContain("From a list of 3, no repeats this year");
    expect(text()).toContain("Tomorrow’s comes at 06:00");
  });

  it("before 06:00 is still yesterday's", () => {
    show(at(5, 3));
    expect(text()).toContain("Fri 4 Dec");
    expect(text()).toContain("The next one comes at 06:00");
  });

  it("shows another on a press and keeps to it, without promising no repeats", () => {
    show();
    press("Another quote");
    expect(text()).toContain(second);
    expect(text()).toContain("From a list of 3");
    expect(text()).not.toContain("no repeats");
    cleanup();
    show();
    expect(text()).toContain(second);
  });

  it("copies the quote with its author and work", async () => {
    const copyText = vi.fn(() => Promise.resolve());
    show(NOW, copyText);
    press("Copy the quote");
    await pass();
    expect(copyText).toHaveBeenCalledWith(`${first}\nSeneca, On Anger`);
    expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  });

  it("is on the dock with its author", async () => {
    vi.useRealTimers();
    render(<LocalTile kind="quoteOfTheDay" id={1} calendar={calendar} core={coreWith()} now={NOW} frame={frame} />);
    const quotes = await loadQuotes();
    const quote = quotes[placeFor(NOW, 366)];
    await vi.waitFor(() => {
      expect(labels()).toEqual([`${quote?.text ?? ""} ${quote?.author ?? ""}`]);
    });
  });
});

describe("Word of the day", () => {
  const word: Word = { word: "petrichor", part: "noun", said: "PET-ri-kor", meaning: "The clean smell of rain on dry ground.", sentence: "We let the petrichor in.", origin: "From Greek petra, stone" };
  const show = () => render(<WordWidget size="L" words={[word]} now={NOW} />);

  it("sets a word too wide for S smaller", () => {
    for (const [long, look] of [
      ["petrichor", "kd-w-display-m"],
      ["conundrum", "kd-w-display-s"],
      ["wanderlust", "kd-w-display-s"],
    ] as const) {
      const { unmount } = render(<WordWidget size="S" words={[{ ...word, word: long }]} now={NOW} />);
      expect(screen.getByText(long).className).toBe(look);
      unmount();
    }
  });

  it("has no speaker where nothing can speak", () => {
    show();
    expect(text()).toContain("petrichorPET-ri-kor");
    expect(text()).toContain("From Greek petra, stone");
    expect(screen.queryByRole("button")).toBeNull();
  });

  const speaking = (voices: { name: string; lang: string; localService: boolean; default: boolean }[]) => {
    const speak = vi.fn();
    vi.stubGlobal("speechSynthesis", { getVoices: () => voices, speak, cancel: vi.fn() });
    vi.stubGlobal(
      "SpeechSynthesisUtterance",
      class {
        voice = null;
        lang = "";
        rate = 1;
        constructor(readonly text: string) {}
      },
    );
    return speak;
  };

  it("speaks with an English voice of this PC, never an online one", () => {
    const speak = speaking([
      { name: "Online", lang: "en-US", localService: false, default: true },
      { name: "Hedda", lang: "de-DE", localService: true, default: false },
      { name: "Hazel", lang: "en-GB", localService: true, default: false },
    ]);
    show();
    press("Hear the word");
    expect(speak).toHaveBeenCalledTimes(1);
    expect(speak.mock.calls[0]?.[0]).toMatchObject({ text: "petrichor", voice: { name: "Hazel" } });
  });

  it("says so when there is only an online voice", () => {
    const speak = speaking([{ name: "Online", lang: "en-US", localService: false, default: true }]);
    show();
    press("Hear the word");
    expect(speak).not.toHaveBeenCalled();
    expect(text()).toContain("No English voice on this PC");
  });
});

const event = (title: string, startMs: number, endMs = startMs, allDay = false): MonthEvent => ({ title, startMs, endMs, allDay, location: null, notes: null, link: null, guests: [] });

describe("the month's events", () => {
  it("counts those that reach into the month, not one that ended as it began", () => {
    const events = [event("Before", at(28, 0, 0, 10), at(1), true), event("Into", at(30, 0, 0, 10), at(2), true), event("In", at(9, 9), at(9, 10)), event("After", monthStart(NOW, 1))];
    expect(eventsIn(events, NOW).map(({ title }) => title)).toEqual(["Into", "In"]);
  });

  it("marks each day an event touches, and not the day it ends on at midnight", () => {
    expect([...busyDays([event("Away", at(8), at(11), true), event("Film", at(14, 22), at(15, 1))])]).toEqual([at(8), at(9), at(10), at(14), at(15)]);
  });

  it("counts today's", () => {
    expect(eventsOn([event("Yesterday", at(4), at(5), true), event("Today", at(5), at(6), true), event("Late", at(5, 23), at(6, 1)), event("Tomorrow", at(6))], NOW)).toHaveLength(2);
  });

  it("says when each is", () => {
    const now = NOW;
    expect(whenText(calendar, event("Planning", at(14, 10), at(14, 12)), now)).toBe("Mon 14, 10:00 to 12:00");
    expect(whenText(calendar, event("Bins", at(14), at(15), true), now)).toBe("Mon 14, all day");
    expect(whenText(calendar, event("Away", at(14), at(17), true), now)).toBe("Mon 14 to Wed 16");
    expect(dayLine(calendar, event("Lunch", at(5, 13)), now)).toBe("Today, 13:00");
    expect(dayLine(calendar, event("New year", monthStart(now, 1) + 9 * HOUR), now)).toBe("Fri 1 Jan");
  });

  it("lists the next ones in order, not one that has begun", () => {
    const events = [event("Third", at(20)), event("On", NOW - HOUR, NOW + HOUR), event("First", at(6)), event("Second", at(7)), event("Later", at(9, 0, 0, 12))];
    expect(comingEvents(events, NOW, 3).map(({ title }) => title)).toEqual(["First", "Second", "Third"]);
    expect(comingEvents([event("Later", monthStart(NOW, 1) + DAY)], NOW, 2, monthStart(NOW, 1))).toEqual([]);
  });
});

describe("Month", () => {
  const view = (events: MonthEvent[], more: Partial<AgendaView> = {}): AgendaView => ({ connected: true, name: "Work", updatedMs: NOW, failed: false, events, ...more });
  const PLAN = event("Quarterly planning", at(14, 10), at(14, 12));

  function link(first: AgendaView, more: Partial<MonthCore> = {}) {
    let hear: () => void = () => undefined;
    let now = first;
    const month: MonthCore = {
      read: () => Promise.resolve(now),
      listen: (heard) => {
        hear = heard;
        return Promise.resolve(() => undefined);
      },
      connect: () => Promise.resolve("notLoaded"),
      paste: () => Promise.resolve(null),
      remove: () => Promise.resolve(),
      ...more,
    };
    return {
      month,
      change: (next: AgendaView) => {
        now = next;
        hear();
      },
    };
  }
  const show = (month: MonthCore, size: "S" | "M" | "L" = "L") => render(<MonthWidget size={size} calendar={calendar} core={coreWith({ month })} now={NOW} />);

  it("marks today and the days with events, and lists the next", async () => {
    show(link(view([PLAN])).month);
    await pass();
    expect(document.querySelector("[aria-current=date]")?.textContent).toBe("5");
    expect([...document.querySelectorAll("[data-busy]")].map((day) => day.textContent)).toEqual(["14"]);
    expect(text()).toContain("1 event");
    expect(text()).toContain("Quarterly planningMon 14, 10:00 to 12:00");
  });

  it("starts the week as Windows does", () => {
    render(<MonthWidget size="S" calendar={{ ...calendar, firstDay: 6 }} core={coreWith()} now={NOW} />);
    expect(document.querySelector(".kl-month")?.textContent).toMatch(/^SMTWTFS2930123456/);
  });

  it("at S is the month alone and asks for no calendar", async () => {
    const read = vi.fn(() => Promise.resolve(view([], { connected: false })));
    show(link(view([]), { read }).month, "S");
    await pass();
    expect(read).not.toHaveBeenCalled();
    expect(text()).toContain("December2026");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("reads again when the calendar changes", async () => {
    const { month, change } = link(view([]));
    show(month);
    await pass();
    expect(text()).toContain("No events");
    expect(text()).toContain("Nothing else this month");
    change(view([PLAN]));
    await pass();
    expect(text()).toContain("Quarterly planning");
  });

  // KD-627: the reading holds so many, so a count of a full one is a least.
  it("says that a very full month may have more events than it counted", async () => {
    const each = (_: unknown, n: number) => ({ ...PLAN, title: `Shift ${String(n)}`, startMs: at(5, 13) + n * 60_000, endMs: at(5, 13) + n * 60_000 });
    const full = Array.from({ length: 2000 }, each);
    const { month, change } = link(view(full.slice(1)));
    show(month);
    await pass();
    expect(text()).toContain("1999 events");
    change(view(full));
    await pass();
    expect(text()).toContain("2000+ events");
  });

  it("says when the calendar can't be reached yet, rather than that it is empty", async () => {
    show(link(view([], { updatedMs: 0, failed: true })).month);
    await pass();
    expect(text()).toContain("Can’t reach your calendar. Trying again soon.");
    expect(text()).not.toMatch(/No events|Nothing/);
  });

  it("without a calendar takes the link from the clipboard, and says when it fails", async () => {
    const connect = vi.fn<MonthCore["connect"]>(() => Promise.resolve("notLoaded"));
    const { month } = link(view([], { connected: false }), { connect, paste: () => Promise.resolve("https://example.com/a.ics") });
    show(month);
    await pass();
    press("Paste calendar link");
    await pass();
    expect(connect).toHaveBeenCalledWith("https://example.com/a.ics");
    expect(text()).toContain("That link did not load.");
    connect.mockResolvedValueOnce("notSaved");
    press("Try again");
    await pass();
    expect(text()).toContain("Couldn’t save the link. Try again.");
    connect.mockResolvedValueOnce("connected");
    press("Try again");
    await pass();
    expect(screen.queryByLabelText("Secret iCal link")).toBeNull();
  });

  it("opens an empty form when the clipboard has no link", async () => {
    const connect = vi.fn<MonthCore["connect"]>(() => Promise.resolve("notLoaded"));
    show(link(view([], { connected: false }), { connect }).month);
    await pass();
    press("Paste calendar link");
    await pass();
    expect(screen.getByLabelText<HTMLInputElement>("Secret iCal link").value).toBe("");
    expect(connect).not.toHaveBeenCalled();
    press("Back");
    expect(text()).toContain("Add your calendar");
  });

  it("says when a removed calendar's link could not be deleted", async () => {
    show(link(view([], { connected: false, linkLeft: "unused" })).month);
    await pass();
    expect(text()).toContain("Calendar removed, but its link couldn’t be deleted from this PC.");
  });

  it("doesn't ask for a calendar when the link can't be read", async () => {
    show(link(view([], { connected: false, linkLeft: "unread" })).month);
    await pass();
    expect(text()).toContain("can’t read your calendar link right now");
    expect(text()).not.toContain("Add your calendar");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("removes the link from the form behind the month's name", async () => {
    const remove = vi.fn(() => Promise.resolve());
    show(link(view([PLAN]), { remove }).month);
    await pass();
    press(/Change the calendar link/);
    press("Remove");
    await pass();
    expect(remove).toHaveBeenCalledTimes(1);
  });

  it("is on the dock with today's date and how many events", async () => {
    render(<LocalTile kind="month" id={1} calendar={calendar} core={coreWith({ month: link(view([event("Lunch", at(5, 13)), PLAN])).month })} now={NOW} frame={frame} />);
    await pass();
    expect(labels()).toEqual(["Saturday 5 December, 1 event"]);
    expect(text()).toBe("5 Dec1 event");
  });
});
