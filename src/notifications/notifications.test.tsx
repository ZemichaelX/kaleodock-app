import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NotificationList, type ListActions } from "./NotificationList";
import { Toast, TOAST_MS } from "./Toast";
import type { ListView, Note } from "./types";

function actions() {
  return {
    setQuiet: vi.fn(),
    dismiss: vi.fn(),
    dismissGroup: vi.fn(),
    clearAll: vi.fn(),
    openSettings: vi.fn(),
    openAccess: vi.fn(),
  } satisfies ListActions;
}

const GROUPS: ListView["groups"] = [
  {
    app: "Slack",
    source: null,
    items: [
      { key: { from: "windows", id: 8 }, title: "Maya in #launch", body: "Pricing page copy is in.", age: "2 min" },
      { key: { from: "windows", id: 7 }, title: "Daniel in #design", body: "New icons are up for review.", age: "18 min" },
    ],
  },
  {
    app: "Timer",
    source: "timer",
    items: [{ key: { from: "kaleo", id: 1 }, title: "Tea is ready", body: "4 min timer.", age: "now" }],
  },
];

describe("the notification list", () => {
  it("lists each app's notifications with how many and how old", () => {
    render(<NotificationList view={{ access: "allowed", quiet: false, groups: GROUPS }} actions={actions()} />);
    const slack = within(screen.getByRole("region", { name: "Slack, 2" }));
    expect(slack.getByText("Maya in #launch")).toBeTruthy();
    expect(slack.getByText("2 min")).toBeTruthy();
    expect(slack.getByText("2", { selector: ".note-count" })).toBeTruthy();
    // One alone shows no count.
    const timer = within(screen.getByRole("region", { name: "Timer, 1" }));
    expect(timer.queryByText("1", { selector: ".note-count" })).toBeNull();
    // A Kaleo source has its icon; a Windows app its initial.
    expect(document.querySelector("[data-icon='timer']")).toBeTruthy();
    expect(document.querySelector(".note-app")?.textContent).toBe("S");
  });

  it("the switch asks for Do Not Disturb, and says what happens while it is on", () => {
    const off = actions();
    const { rerender } = render(
      <NotificationList view={{ access: "allowed", quiet: false, groups: GROUPS }} actions={off} />,
    );
    const toggle = screen.getByRole("switch", { name: "Do not disturb" });
    expect(toggle.getAttribute("aria-checked")).toBe("false");
    expect(screen.queryByText(/wait here without a toast/)).toBeNull();
    fireEvent.click(toggle);
    expect(off.setQuiet).toHaveBeenCalledWith(true);
    rerender(<NotificationList view={{ access: "allowed", quiet: true, groups: GROUPS }} actions={off} />);
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("true");
    expect(screen.getByText("Quiet for now. New ones wait here without a toast.")).toBeTruthy();
    fireEvent.click(screen.getByRole("switch"));
    expect(off.setQuiet).toHaveBeenLastCalledWith(false);
  });

  it("where it can't be switched, the switch is off limits", () => {
    const rest: ListActions = { ...actions(), setQuiet: undefined };
    render(<NotificationList view={{ access: "allowed", quiet: false, groups: [] }} actions={rest} />);
    expect(screen.getByRole<HTMLButtonElement>("switch").disabled).toBe(true);
  });

  it("a group's close dismisses the group, Clear all everything", () => {
    const told = actions();
    render(<NotificationList view={{ access: "allowed", quiet: false, groups: GROUPS }} actions={told} />);
    fireEvent.click(screen.getByRole("button", { name: "Dismiss Slack" }));
    expect(told.dismissGroup).toHaveBeenCalledWith({ app: "Slack", source: null });
    fireEvent.click(screen.getByRole("button", { name: "Dismiss Timer" }));
    expect(told.dismissGroup).toHaveBeenLastCalledWith({ app: "Timer", source: "timer" });
    fireEvent.click(screen.getByRole("button", { name: "Clear all" }));
    expect(told.clearAll).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Notification settings" }));
    expect(told.openSettings).toHaveBeenCalledTimes(1);
  });

  it("empty says so, with nothing to clear", () => {
    render(<NotificationList view={{ access: "allowed", quiet: false, groups: [] }} actions={actions()} />);
    expect(screen.getByText("All caught up")).toBeTruthy();
    expect(screen.getByText("New notifications land here.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Clear all" })).toBeNull();
  });

  it("with access off it says one line and opens Windows' page, never switching it", () => {
    const told = actions();
    render(<NotificationList view={{ access: "denied", quiet: false, groups: [] }} actions={told} />);
    expect(screen.getByText("Windows notifications show here once access is on.")).toBeTruthy();
    expect(screen.queryByText("All caught up")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open notification settings" }));
    expect(told.openAccess).toHaveBeenCalledTimes(1);
  });

  it("with access off, Kaleo's own still show under the line", () => {
    render(
      <NotificationList
        view={{ access: "denied", quiet: false, groups: GROUPS.slice(1) }}
        actions={actions()}
      />,
    );
    expect(screen.getByText("Windows notifications show here once access is on.")).toBeTruthy();
    expect(screen.getByText("Tea is ready")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Clear all" })).toBeTruthy();
  });
});

describe("Kaleo's toast", () => {
  const NOTE: Note = {
    id: 4,
    source: "timer",
    title: "Tea is ready",
    body: "4 min timer, started at 16:20.",
    atMs: 0,
    actions: [
      { label: "Start again", id: "again" },
      { label: "Dismiss", id: "dismiss" },
    ],
  };
  const told = () => ({ act: vi.fn(), dismiss: vi.fn(), done: vi.fn() });

  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("shows what it is about, and goes when its time runs out", () => {
    const calls = told();
    render(<Toast note={NOTE} actions={calls} />);
    expect(screen.getByText("Timer")).toBeTruthy();
    expect(screen.getByText("Tea is ready")).toBeTruthy();
    expect(screen.getByText("now")).toBeTruthy();
    act(() => {
      vi.advanceTimersByTime(TOAST_MS - 1);
    });
    expect(calls.done).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(calls.done).toHaveBeenCalledWith(4);
  });

  it("the pointer keeps it open, and its time starts over when it leaves", () => {
    const calls = told();
    render(<Toast note={NOTE} actions={calls} />);
    act(() => {
      vi.advanceTimersByTime(5000);
    });
    fireEvent.pointerEnter(screen.getByRole("status"));
    expect(screen.getByText("Kept open")).toBeTruthy();
    expect(document.querySelector(".note-toast-time")).toBeNull();
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(calls.done).not.toHaveBeenCalled();
    // Its close button takes the toast away; the notification stays in the list.
    expect(screen.getByRole("button", { name: "Close" })).toBeTruthy();
    fireEvent.pointerLeave(screen.getByRole("status"));
    act(() => {
      vi.advanceTimersByTime(TOAST_MS - 1);
    });
    expect(calls.done).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(calls.done).toHaveBeenCalledTimes(1);
  });

  it("a button sends its id back; Dismiss dismisses", () => {
    const calls = told();
    render(<Toast note={NOTE} actions={calls} />);
    fireEvent.click(screen.getByRole("button", { name: "Start again" }));
    expect(calls.act).toHaveBeenCalledWith(4, "again");
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(calls.dismiss).toHaveBeenCalledWith(4);
    expect(calls.act).toHaveBeenCalledTimes(1);
  });

  it("a new notification gets its own full time", () => {
    const calls = told();
    const { rerender } = render(<Toast note={NOTE} actions={calls} />);
    act(() => {
      vi.advanceTimersByTime(5000);
    });
    rerender(<Toast note={{ ...NOTE, id: 5, title: "Eggs are ready" }} actions={calls} />);
    act(() => {
      vi.advanceTimersByTime(5000);
    });
    expect(calls.done).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(calls.done).toHaveBeenCalledWith(5);
  });
});
