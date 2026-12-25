import { act, fireEvent, render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AgendaView, CalendarView, LinkAnswer } from "../ipc/bindings";
import type { AgendaEvent } from "./agenda";
import { NextEventWidget } from "./NextEventWidget";
import type { AgendaCore } from "./NextEventWidget";

const gb: CalendarView = {
  locale: "en-GB",
  firstDay: 0,
  firstWeek: 2,
  hour12: false,
};
const at = (day: number, hour: number, minute = 0) =>
  new Date(2026, 11, day, hour, minute).getTime();
// Figma's board: 21:27, the release notes at 22:15.
const now = at(22, 21, 27);

function event(
  title: string,
  start: number,
  end: number,
  notes: string | null = null,
): AgendaEvent {
  return {
    title,
    startMs: start,
    endMs: end,
    allDay: false,
    location: null,
    notes,
    link: null,
    guests: [],
  };
}

const agenda: AgendaView = {
  connected: true,
  name: "Work",
  updatedMs: now,
  failed: false,
  events: [
    event(
      "Write release notes",
      at(22, 22, 15),
      at(22, 23),
      "Draft the notes from this week's changelog.",
    ),
    event("Brunch with Sarah Chen", at(23, 11), at(23, 12, 30)),
    event("Plan the week", at(23, 19), at(23, 19, 30)),
  ],
};
const none: AgendaView = {
  connected: false,
  name: null,
  updatedMs: 0,
  failed: false,
  events: [],
};

function fakeCore(
  view: AgendaView = none,
  link: string | null = null,
  answer: LinkAnswer = "connected",
): AgendaCore {
  return {
    read: vi.fn(() => Promise.resolve(view)),
    listen: vi.fn(() => Promise.resolve(() => undefined)),
    connect: vi.fn(() => Promise.resolve(answer)),
    paste: vi.fn(() => Promise.resolve(link)),
    remove: vi.fn(() => Promise.resolve()),
    takeKeyboard: vi.fn(),
  };
}

describe("Next event", () => {
  it("draws Figma's S, M and L", () => {
    const core = fakeCore();
    const s = render(
      <NextEventWidget
        size="S"
        calendar={gb}
        core={core}
        agenda={agenda}
        now={now}
      />,
    );
    expect(s.getByText("Write release notes")).toBeTruthy();
    expect(s.getByText("22:15, in 48 min")).toBeTruthy();
    expect(s.getByText("Then free until 11:00 tomorrow")).toBeTruthy();
    s.unmount();

    const m = render(
      <NextEventWidget
        size="M"
        calendar={gb}
        core={core}
        agenda={agenda}
        now={now}
      />,
    );
    expect(m.getByText("In 48 min")).toBeTruthy();
    // Inside the labelled button Narrator would not read it.
    expect(m.getByText("In 48 min").closest("button")).toBeNull();
    expect(m.getByText("22:15 to 23:00, Work")).toBeTruthy();
    m.unmount();

    const l = render(
      <NextEventWidget
        size="L"
        calendar={gb}
        core={core}
        agenda={agenda}
        now={now}
      />,
    );
    expect(l.getByText("Today, 22:15 to 23:00")).toBeTruthy();
    expect(
      l.getByText("Work calendar. Draft the notes from this week's changelog."),
    ).toBeTruthy();
    expect(l.getByText("Tomorrow")).toBeTruthy();
    expect(l.getByText("Brunch with Sarah Chen")).toBeTruthy();
    expect(l.getByText("19:00 to 19:30")).toBeTruthy();
  });

  it("asks for a calendar before one is set", async () => {
    const view = render(
      <NextEventWidget size="L" calendar={gb} core={fakeCore()} now={now} />,
    );
    await act(async () => {
      await Promise.resolve();
    });
    expect(view.getByText("Add your calendar")).toBeTruthy();
    expect(
      view.getByRole("button", { name: "Paste calendar link" }),
    ).toBeTruthy();
  });

  it("says when a removed calendar's link could not be deleted", async () => {
    const left = fakeCore({ ...none, linkLeft: "unused" });
    for (const size of ["S", "M", "L"] as const) {
      const view = render(
        <NextEventWidget size={size} calendar={gb} core={left} now={now} />,
      );
      await act(async () => {
        await Promise.resolve();
      });
      expect(view.getByRole("status").textContent).toMatch(
        /emoved, but its link couldn’t be deleted/,
      );
      expect(view.getByRole("button", { name: /^Paste/ })).toBeTruthy();
      view.unmount();
    }
  });

  it("doesn't ask for a calendar when the link can't be read, or isn't yet", async () => {
    for (const size of ["S", "M", "L"] as const) {
      const view = render(
        <NextEventWidget
          size={size}
          calendar={gb}
          core={fakeCore({ ...none, linkLeft: "unread" })}
          now={now}
        />,
      );
      expect(view.container.textContent).toBe("");
      await act(async () => {
        await Promise.resolve();
      });
      expect(view.getByRole("status").textContent).toMatch(
        /an’t read your calendar link/,
      );
      expect(view.queryByRole("button")).toBeNull();
      expect(view.queryByText("Add your calendar")).toBeNull();
      view.unmount();
    }
  });

  it("closes the form when the calendar was removed while it was read", async () => {
    const link = "https://fieldnote.example/a.ics";
    const core = fakeCore(none, link, "overtaken");
    const view = render(
      <NextEventWidget size="M" calendar={gb} core={core} now={now} />,
    );
    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(
        view.getByRole("button", { name: "Paste calendar link" }),
      );
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(core.connect).toHaveBeenCalledWith(link);
    expect(view.queryByRole("textbox")).toBeNull();
    expect(
      view.getByRole("button", { name: "Paste calendar link" }),
    ).toBeTruthy();
  });

  it("reads a link pasted off the clipboard at once", async () => {
    const link =
      "https://calendar.google.com/calendar/ical/a/private-b/basic.ics";
    const core = fakeCore(none, link);
    const view = render(
      <NextEventWidget size="M" calendar={gb} core={core} now={now} />,
    );
    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(
        view.getByRole("button", { name: "Paste calendar link" }),
      );
      await Promise.resolve();
    });
    expect(core.connect).toHaveBeenCalledWith(link);
    expect(core.takeKeyboard).toHaveBeenCalled();
    // Connected: the form closes and the core's event brings the events.
    expect(view.queryByRole("textbox")).toBeNull();
  });

  it.each([
    ["notLoaded", /^That link did not load/],
    ["notReached", /^Can’t reach your calendar\. Check your internet connection/],
    ["busy", /^Your calendar’s server has a problem right now\. Try again in a few minutes\.$/],
    ["notSaved", /^Couldn’t save the link\. Try again\.$/],
  ] as const)("says why a link wasn't kept: %s", async (answer, words) => {
    const core = fakeCore(none, null, answer);
    const view = render(
      <NextEventWidget size="M" calendar={gb} core={core} now={now} />,
    );
    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(
        view.getByRole("button", { name: "Paste calendar link" }),
      );
      await Promise.resolve();
    });
    const field = view.getByRole("textbox", { name: "Secret iCal link" });
    fireEvent.change(field, {
      target: { value: "https://example.com/public" },
    });
    await act(async () => {
      fireEvent.click(view.getByRole("button", { name: "Connect" }));
      await Promise.resolve();
    });
    expect(view.getByText(words)).toBeTruthy();
    expect(view.getByRole("button", { name: "Try again" })).toBeTruthy();
    expect(core.remove).not.toHaveBeenCalled();
  });

  it("removes the calendar from the heading's form", async () => {
    const core = fakeCore(agenda);
    const view = render(
      <NextEventWidget size="M" calendar={gb} core={core} now={now} />,
    );
    await act(async () => {
      await Promise.resolve();
    });
    fireEvent.click(
      view.getByRole("button", {
        name: "Next event. Change the calendar link",
      }),
    );
    await act(async () => {
      fireEvent.click(view.getByRole("button", { name: "Remove" }));
      await Promise.resolve();
    });
    expect(core.remove).toHaveBeenCalled();
  });

  it("says when the week is free", async () => {
    const view = render(
      <NextEventWidget
        size="M"
        calendar={gb}
        core={fakeCore()}
        agenda={{ ...agenda, events: [] }}
        now={now}
      />,
    );
    await act(async () => {
      await Promise.resolve();
    });
    expect(view.getByText("Nothing on the calendar this week")).toBeTruthy();
  });
});
