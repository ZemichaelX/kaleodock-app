import { describe, expect, it } from "vitest";

import {
  ALL,
  called,
  EVENT_AHEAD_MS,
  freed,
  heard,
  nextTurn,
  NO_CALLS,
  NONE,
  NOTHING_HEARD,
  shows,
  songOf,
  type Calls,
  type Heard,
  type Times,
  type Way,
} from "./aside";

const T = 1_000_000;
const NO_TIMES: Times = { timerEndsAt: null, eventStartsAt: null };
const UNDER: Way = { mode: "automatic", covered: true, called: false };

/** What is heard, one step after another, each `gap` ms after the last. */
function steps(from: number, gap: number, each: Heard[]): Calls {
  let calls = NO_CALLS;
  let was = NOTHING_HEARD;
  each.forEach((now, at) => {
    calls = heard(calls, was, now, from + at * gap);
    was = now;
  });
  return calls;
}

const song = (name: string | null): Heard => ({ ...NOTHING_HEARD, song: name });

describe("a song under a window (KD-419)", () => {
  it("shows for 4 s from its start, and not after", () => {
    const calls = steps(T, 0, [song("One\nA")]);
    expect(called(calls, NO_TIMES, T).music).toBe(true);
    expect(called(calls, NO_TIMES, T + 3999).music).toBe(true);
    expect(called(calls, NO_TIMES, T + 4000).music).toBe(false);
  });

  it("begins its 4 s again with each skip, with no gap between them", () => {
    // Ten songs in 5 s, looked at every 100 ms with what was heard by then.
    const names = Array.from({ length: 10 }, (_, at) => song(`Song ${String(at)}\nA`));
    const last = T + 9 * 500;
    for (let now = T; now < last + 4000; now += 100) {
      const soFar = names.slice(0, Math.min(10, Math.floor((now - T) / 500) + 1));
      expect(called(steps(T, 500, soFar), NO_TIMES, now).music, String(now - T)).toBe(true);
    }
    expect(called(steps(T, 500, names), NO_TIMES, last + 4000).music).toBe(false);
  });

  it("has its whole 4 s after a message it starts under, and is called all along", () => {
    const free = T + 2000;
    const calls = heard(NO_CALLS, NOTHING_HEARD, song("One\nA"), T, free);
    for (const now of [T, T + 1999, free, free + 3999]) {
      expect(called(calls, NO_TIMES, now).music, String(now - T)).toBe(true);
    }
    expect(called(calls, NO_TIMES, free + 4000).music).toBe(false);
    expect(nextTurn(calls, NO_TIMES, T)).toBe(free + 4000);
    // The message is dismissed early: the 4 s start then.
    expect(freed(calls, T + 500).song).toBe(T + 500);
    // One that was over already moves nothing.
    expect(heard(NO_CALLS, NOTHING_HEARD, song("One\nA"), T, T - 1).song).toBe(T);
    expect(freed(calls, free + 10)).toBe(calls);
  });

  it("is not called again by its cover coming later or by being read again", () => {
    const calls = steps(T, 3000, [song("One\nA"), song("One\nA"), song("One\nA")]);
    expect(calls.song).toBe(T);
    expect(called(calls, NO_TIMES, T + 6500).music).toBe(false);
  });

  it("is called again when it goes on after a pause", () => {
    const calls = steps(T, 10_000, [song("One\nA"), song(null), song("One\nA")]);
    expect(calls.song).toBe(T + 20_000);
    // Paused, nothing is called anew.
    expect(steps(T, 10_000, [song("One\nA"), song(null)]).song).toBe(T);
  });

  it("goes by what plays: a paused or nameless view is no song", () => {
    expect(songOf(null)).toBeNull();
    expect(songOf({ title: "One", artist: "A", playing: false })).toBeNull();
    expect(songOf({ title: "", artist: "", playing: true })).toBeNull();
    expect(songOf({ title: "One", artist: "A", playing: true })).toBe("One\nA");
    expect(songOf({ title: "One", artist: "A", playing: true })).not.toBe(
      songOf({ title: "One", artist: "B", playing: true }),
    );
  });
});

describe("a song by the core's own count (KD-420)", () => {
  const view = { title: "One", artist: "A", playing: true, song: 7 };

  it("is another song only when the count goes up", () => {
    // Other words for the same song: a call by its words would be one more.
    expect(songOf({ ...view, artist: "A, B" })).toBe(songOf(view));
    // Another song with the same words.
    expect(songOf({ ...view, song: 8 })).not.toBe(songOf(view));
    expect(songOf({ ...view, playing: false })).toBeNull();
  });
});

describe("a timer under a window", () => {
  it("shows 4 s from its start, then from 10 s before its end until it is over", () => {
    const calls = steps(T, 0, [{ ...NOTHING_HEARD, timer: "quick" }]);
    const times: Times = { timerEndsAt: T + 60_000, eventStartsAt: null };
    expect(called(calls, times, T + 3999).timer).toBe(true);
    expect(called(calls, times, T + 4000).timer).toBe(false);
    expect(called(calls, times, T + 49_999).timer).toBe(false);
    expect(called(calls, times, T + 50_000).timer).toBe(true);
    expect(called(calls, times, T + 60_000).timer).toBe(true);
  });

  it("is called again when another one starts, or the same one goes on", () => {
    const tick = (timer: string | null): Heard => ({ ...NOTHING_HEARD, timer });
    expect(steps(T, 1000, [tick("focus:1"), tick("break:1")]).timer).toBe(T + 1000);
    expect(steps(T, 1000, [tick("quick"), tick(null), tick("quick")]).timer).toBe(T + 2000);
    expect(steps(T, 1000, [tick("quick"), tick("quick")]).timer).toBe(T);
  });
});

describe("an event under a window", () => {
  const starts = T + EVENT_AHEAD_MS;
  const times: Times = { timerEndsAt: null, eventStartsAt: starts };

  it("shows 4 s five minutes before, and 10 s when it starts", () => {
    expect(called(NO_CALLS, times, T - 1).event).toBe(false);
    expect(called(NO_CALLS, times, T).event).toBe(true);
    expect(called(NO_CALLS, times, T + 3999).event).toBe(true);
    expect(called(NO_CALLS, times, T + 4000).event).toBe(false);
    expect(called(NO_CALLS, times, starts - 1).event).toBe(false);
    expect(called(NO_CALLS, times, starts).event).toBe(true);
    expect(called(NO_CALLS, times, starts + 9999).event).toBe(true);
    expect(called(NO_CALLS, times, starts + 10_000).event).toBe(false);
  });
});

describe("Do Not Disturb under a window", () => {
  it("shows 4 s from when it comes on, and not when it stays on", () => {
    const on: Heard = { ...NOTHING_HEARD, quiet: true };
    const calls = steps(T, 1000, [on, on, on]);
    expect(calls.quiet).toBe(T);
    expect(called(calls, NO_TIMES, T + 3999).quiet).toBe(true);
    expect(called(calls, NO_TIMES, T + 4000).quiet).toBe(false);
  });
});

describe("when to look again", () => {
  it("is each moment the answer may change, in order, and nothing after the last", () => {
    const calls: Calls = { song: T, timer: T - 1000, quiet: null };
    const times: Times = { timerEndsAt: T + 60_000, eventStartsAt: T + 20 * 60_000 };
    const turns: number[] = [];
    let now = T;
    for (;;) {
      const next = nextTurn(calls, times, now);
      if (next === null) break;
      expect(next).toBeGreaterThan(now);
      turns.push(next - T);
      now = next;
    }
    expect(turns).toEqual([
      3000, // the timer's 4 s are over
      4000, // the song's
      50_000, // 10 s before the timer's end
      60_000, // its end
      15 * 60_000, // five minutes before the event
      15 * 60_000 + 4000,
      20 * 60_000, // it starts
      20 * 60_000 + 10_000,
    ]);
    // Between two of them the answer never changes.
    for (const [from, to] of [
      [0, 2999],
      [3000, 3999],
      [4000, 49_999],
      [50_000, 15 * 60_000 - 1],
    ] as const) {
      expect(called(calls, times, T + from)).toEqual(called(calls, times, T + to));
    }
  });

  it("is never, with nothing called and nothing ahead", () => {
    expect(nextTurn(NO_CALLS, NO_TIMES, T)).toBeNull();
  });
});

describe("what shows", () => {
  const calls = steps(T, 0, [song("One\nA")]);

  it("is everything with nothing under the Island, on Always, and by hand", () => {
    expect(shows({ ...UNDER, covered: false }, false, NO_CALLS, NO_TIMES, T)).toEqual(ALL);
    expect(shows({ ...UNDER, mode: "always" }, false, NO_CALLS, NO_TIMES, T)).toEqual(ALL);
    expect(shows({ ...UNDER, called: true }, false, NO_CALLS, NO_TIMES, T)).toEqual(ALL);
    expect(shows(UNDER, true, NO_CALLS, NO_TIMES, T)).toEqual(ALL);
  });

  it("is only what is called with a window under it", () => {
    expect(shows(UNDER, false, calls, NO_TIMES, T + 1000)).toEqual({ ...NONE, music: true });
    expect(shows(UNDER, false, calls, NO_TIMES, T + 5000)).toEqual(NONE);
  });

  it("is the same while it is not known what is under it: it never shows and then goes", () => {
    expect(shows({ ...UNDER, covered: null }, false, calls, NO_TIMES, T + 5000)).toEqual(NONE);
    expect(shows({ ...UNDER, covered: null }, false, calls, NO_TIMES, T + 1000).music).toBe(true);
  });

  it("is nothing on Off, by hand or not", () => {
    expect(shows({ ...UNDER, mode: "off", covered: false, called: true }, true, calls, NO_TIMES, T)).toEqual(NONE);
  });
});
