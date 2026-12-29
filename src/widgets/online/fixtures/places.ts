// A line to a server and a day of history, for the tests and the design
// shots: Figma's figures. The events are written by hand in the shape of
// Wikipedia's (crates/core/src/online/fixtures/onthisday-12-05.json).
import type { HistoryDay } from "../../../ipc/bindings";
import type { Reading } from "../core";
import type { LatencyTrend } from "../latency";

/** 5 December 2026, 21:27 on this PC's clock. */
export const PLACES_NOW = new Date(2026, 11, 5, 21, 27).getTime();

const answers = [24, 23, 25, 22, 24, 26, 24, 31, 27, 24, 22, 25, 23, 24, 24];

export const line: Reading<LatencyTrend> = {
  value: {
    samples: answers.map((ms, at) => ({ at: PLACES_NOW - (answers.length - at) * 5_000, ms })),
    network: "Studio 5G",
  },
  updatedMs: PLACES_NOW - 5_000,
  health: "good",
  nextMs: PLACES_NOW,
};

const wiki = (page: string) => `https://en.wikipedia.org/wiki/${page}`;

export const history: Reading<HistoryDay> = {
  value: {
    month: 12,
    day: 5,
    events: [
      { year: 1933, text: "Prohibition ended in the United States.", link: wiki("Prohibition_in_the_United_States") },
      { year: 1952, text: "A thick smog settled over London, and stayed for five days.", link: wiki("Great_Smog_of_London") },
      {
        year: 1945,
        text: "Flight 19, a group of five United States Navy bombers, vanished off the coast of Florida.",
        link: wiki("Flight_19"),
      },
      {
        year: 1848,
        text: "In a message to the United States Congress, President James K. Polk confirmed that large amounts of gold had been found in California.",
        link: wiki("James_K._Polk"),
      },
    ],
  },
  updatedMs: PLACES_NOW - 3_600_000,
  health: "good",
  nextMs: PLACES_NOW + 3_600_000,
};
