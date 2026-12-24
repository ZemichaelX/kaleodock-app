import { describe, expect, it } from "vitest";
import type { AgendaEvent } from "./agenda";
import {
  dayWord,
  eventsOf,
  freeAfter,
  islandEvent,
  laterEvents,
  nextChange,
  nextEvent,
  span,
  untilWord,
  wordsFor,
} from "./agenda";

const at = (day: number, hour: number, minute = 0) =>
  new Date(2026, 11, day, hour, minute).getTime();

function event(
  title: string,
  start: number,
  end: number,
  allDay = false,
): AgendaEvent {
  return {
    title,
    startMs: start,
    endMs: end,
    allDay,
    location: null,
    notes: null,
    link: null,
    guests: [],
  };
}

const words = wordsFor("en-GB", false);
const notes = event("Write release notes", at(22, 22, 15), at(22, 23));
const brunch = event("Brunch with Sarah Chen", at(23, 11), at(23, 12, 30));
const plan = event("Plan the week", at(23, 19), at(23, 19, 30));
const birthday = event("Ada's birthday", at(22, 0), at(23, 0), true);
const events = [birthday, notes, brunch, plan];

describe("the next event", () => {
  it("skips ones that ended, and all-day ones while a timed one is left", () => {
    expect(nextEvent(events, at(22, 21, 27))).toBe(notes);
    expect(nextEvent(events, at(22, 22, 30))).toBe(notes);
    expect(nextEvent(events, at(22, 23, 1))).toBe(brunch);
  });

  it("falls back to an all-day event, with its day and no time", () => {
    const trip = { ...birthday, title: "Trip", startMs: at(23, 0), endMs: at(26, 0) };
    expect(nextEvent([trip, birthday], at(22, 12))).toBe(birthday);
    expect(nextEvent([trip, birthday], at(23, 12))).toBe(trip);
    expect(nextEvent([trip], at(26, 1))).toBeNull();
    expect(untilWord(words, trip, at(22, 12))).toBe("Tomorrow");
    expect(untilWord(words, trip, at(24, 12))).toBe("Today");
    expect(span(words, trip)).toBe("all day");
    expect(freeAfter(words, [trip], trip)).toBe("Nothing with a time this week");
  });

  it("keeps an event with no end for 5 minutes", () => {
    const call = event("Call", at(22, 10), at(22, 10));
    expect(nextEvent([call], at(22, 10, 4))).toBe(call);
    expect(nextEvent([call], at(22, 10, 5))).toBeNull();
  });

  it("lists what comes after, in order", () => {
    expect(laterEvents([plan, brunch, notes, birthday], notes)).toEqual([
      brunch,
      plan,
    ]);
  });
});

describe("words", () => {
  it("says how long until it starts", () => {
    expect(untilWord(words, notes, at(22, 21, 27))).toBe("In 48 min");
    expect(untilWord(words, notes, at(22, 20, 15))).toBe("In 2 h");
    expect(untilWord(words, notes, at(22, 20, 5))).toBe("In 2 h 10 min");
    expect(untilWord(words, notes, at(22, 22, 20))).toBe("Now");
    expect(untilWord(words, brunch, at(22, 21))).toBe("Tomorrow");
    expect(untilWord(words, plan, at(21, 21))).toBe("Wednesday");
  });

  it("names the day and the span", () => {
    expect(dayWord(words, notes.startMs, at(22, 9))).toBe("Today");
    expect(span(words, notes)).toBe("22:15 to 23:00");
    expect(span(words, event("Call", at(22, 10), at(22, 10)))).toBe("10:00");
  });

  it("says when the user is free again", () => {
    expect(freeAfter(words, events, notes)).toBe(
      "Then free until 11:00 tomorrow",
    );
    expect(freeAfter(words, events, brunch)).toBe("Then free until 19:00");
    expect(freeAfter(words, events, plan)).toBe("Then free all week");
    const back = event("Next", at(22, 23), at(22, 23, 30));
    expect(freeAfter(words, [notes, back], notes)).toBe(
      "Then straight into the next",
    );
    const later = event("Later", at(26, 9), at(26, 10));
    expect(freeAfter(words, [notes, later], notes)).toBe(
      "Then free until Saturday, 09:00",
    );
  });
});

describe("the Island's Next event", () => {
  it("shows from 30 minutes before until 5 minutes after the start", () => {
    expect(islandEvent(events, at(22, 21, 44))).toBeNull();
    expect(islandEvent(events, at(22, 21, 45))).toBe(notes);
    expect(islandEvent(events, at(22, 22, 19))).toBe(notes);
    expect(islandEvent(events, at(22, 22, 20))).toBeNull();
  });

  it("never shows an all-day event", () => {
    expect(islandEvent([birthday], at(22, 12))).toBeNull();
  });

  it("waits for the next change, not a tick", () => {
    expect(nextChange(events, at(22, 12))).toBe(at(22, 21, 45));
    expect(nextChange(events, at(22, 21, 50) + 12_000)).toBe(at(22, 21, 51));
    expect(nextChange([birthday], at(22, 12))).toBeNull();
  });
});

describe("an event without a title", () => {
  it("says so in every calendar widget", () => {
    const one = { startMs: at(7, 9), endMs: at(7, 10), allDay: false };
    const titles = ["", "   ", "Lunch"].map((title) => ({ ...one, title }));
    const view = { connected: true, fetchedAtMs: at(7, 8), failed: false, stuck: false, events: titles };
    expect(eventsOf(view as unknown as Parameters<typeof eventsOf>[0]).map((event) => event.title)).toEqual(["No title", "No title", "Lunch"]);
  });
});
