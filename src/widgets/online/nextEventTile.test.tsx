import { render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AgendaView } from "../../ipc/bindings";
import { NextEventTile } from "./agendaTiles";
import type { OnlineCore } from "./core";

const now = new Date(2026, 11, 5, 21, 27).getTime();
const at = (day: number, hour: number, minute: number) => new Date(2026, 11, day, hour, minute).getTime();
const event = (title: string, startMs: number, allDay = false) => ({
  title,
  startMs,
  endMs: startMs + 45 * 60_000,
  allDay,
  location: null,
  notes: null,
  link: null,
  guests: [],
});

function show(view: Partial<AgendaView>, hour12 = false) {
  const full: AgendaView = { connected: true, name: "Work", updatedMs: now, failed: false, events: [], ...view };
  const meetings = {
    read: vi.fn(() => Promise.resolve(full)),
    listen: vi.fn(() => Promise.resolve(() => undefined)),
  };
  render(
    <NextEventTile
      calendar={{ locale: "en-GB", hour12 }}
      core={{ meetings } as unknown as OnlineCore}
      now={now}
      frame={({ label, children }) => (
        <div role="group" aria-label={label}>
          {children}
        </div>
      )}
    />,
  );
}

describe("Next event in the dock", () => {
  it.each([
    ["today", [event("Release notes", at(5, 22, 15))], "22:15Release notes"],
    ["tomorrow", [event("Design review", at(6, 9, 0))], "09:00Tomorrow, Design review"],
    ["later in the week", [event("Plan the week", at(9, 9, 0))], "09:00Wed, Plan the week"],
    ["on now", [event("Stand-up", at(5, 21, 20))], "NowStand-up"],
    ["after one that is over", [event("Lunch", at(5, 12, 0)), event("Release notes", at(5, 22, 15))], "22:15Release notes"],
    ["never an all-day one", [event("Birthday", at(5, 0, 0), true)], "Nothing this week"],
    ["with nothing ahead", [], "Nothing this week"],
  ])("%s", async (_, events, text) => {
    show({ events });
    await waitFor(() => {
      expect(screen.getByRole("group").textContent).toBe(text);
    });
  });

  it("says the time and the event to Narrator", async () => {
    show({ events: [event("Release notes", at(5, 22, 15))] });
    expect(await screen.findByRole("group", { name: "Next event, 22:15, Release notes" })).toBeTruthy();
  });

  it("without a calendar it says so", async () => {
    show({ connected: false, updatedMs: 0 });
    expect((await screen.findByRole("group", { name: "Next event, no calendar yet" })).textContent).toBe("No calendar yet");
  });

  it("doesn't say there is no calendar when the link can't be read", async () => {
    show({ connected: false, updatedMs: 0, linkLeft: "unread" });
    expect((await screen.findByRole("group", { name: "Next event, can’t read your calendar link" })).textContent).toBe(
      "Can’t read calendar",
    );
  });

  it("before the first read it shows only its icon", async () => {
    show({ updatedMs: 0 });
    expect((await screen.findByRole("group", { name: "Next event" })).textContent).toBe("");
  });
});
