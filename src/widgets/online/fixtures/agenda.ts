// A week of the user's calendar for the tests and the design shots:
// Figma's evening and week, on a Tuesday of 2026.
import type { AgendaGuest, AgendaView_Serialize as AgendaView } from "../../../ipc/bindings";

/** 22 December 2026, `day` days on, on this PC's clock. */
export const at = (day: number, hour: number, minute = 0): number => new Date(2026, 11, 22 + day, hour, minute).getTime();
export const AGENDA_NOW = at(0, 21, 27);
export const CALL = "https://meet.google.com/abc-defg-hij";

type Line = readonly [title: string, start: number, end: number, link?: string, guests?: AgendaGuest[]];

const lines: readonly Line[] = [
  ["Gym", at(0, 19), at(0, 20)],
  [
    "Call with Alex Morgan",
    at(0, 21),
    at(0, 22),
    CALL,
    [
      { name: "Alex Morgan", reply: "yes" },
      { name: "Sarah Chen", reply: "maybe" },
    ],
  ],
  ["Write release notes", at(0, 22, 15), at(0, 23)],
  ["Brunch with Sarah Chen", at(1, 11), at(1, 12, 30)],
  ["Sprint planning", at(2, 10), at(2, 11), "https://example.zoom.us/j/1"],
  ["Retro", at(2, 16), at(2, 17)],
  ["Design review", at(3, 14), at(3, 15)],
  ["Papertrans sync", at(4, 11), at(4, 11, 30)],
  ["1:1 with Daniel Park", at(5, 10), at(5, 10, 30)],
];

export const agenda: AgendaView = {
  connected: true,
  linkLeft: null,
  name: "Work",
  updatedMs: AGENDA_NOW - 60_000,
  failed: false,
  health: "good",
  nextMs: AGENDA_NOW + 15 * 60_000,
  clockWrong: false,
  events: [
    ...lines.map(([title, startMs, endMs, link = null, guests = []]) => ({
      title,
      startMs,
      endMs,
      allDay: false,
      location: null,
      notes: null,
      link,
      guests,
    })),
    {
      title: "Release day",
      startMs: at(6, 0),
      endMs: at(7, 0),
      allDay: true,
      location: null,
      notes: null,
      link: null,
      guests: [],
    },
  ],
};
