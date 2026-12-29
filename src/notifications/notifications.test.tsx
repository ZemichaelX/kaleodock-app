import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { GlassLook } from "../ipc/core";
import { readFileSync } from "node:fs";
import { NotificationList, type ListActions } from "./NotificationList";
import { at, sensor } from "../island/testing";
import { boxParts } from "./pointer";
import { missedLines, Toast, TOAST_MS, TWO_QUESTIONS_MS } from "./Toast";
import { LEAVE_MS, ToastWindow, type ToastCore } from "./ToastWindow";
import type { SceneName } from "../ipc/bindings";
import { SCENE_ICON, type ListView, type Note } from "./types";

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
    expect(screen.queryByText(/wait here and don’t pop up/)).toBeNull();
    fireEvent.click(toggle);
    expect(off.setQuiet).toHaveBeenCalledWith(true);
    rerender(<NotificationList view={{ access: "allowed", quiet: true, groups: GROUPS }} actions={off} />);
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("true");
    expect(screen.getByText("Quiet for now. New ones wait here and don’t pop up.")).toBeTruthy();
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

  describe("with more than fits (KD-081)", () => {
    const css = readFileSync("src/notifications/notifications.css", "utf8");
    const rule = (selector: string) =>
      new RegExp(`(?:^|\\n)${selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} \\{([^}]*)\\}`).exec(css)?.[1] ?? "";

    it("only the groups are in the part that scrolls: the heading, the switch and the two actions stay", () => {
      const { container } = render(
        <NotificationList view={{ access: "allowed", quiet: true, groups: GROUPS }} actions={actions()} />,
      );
      const groups = container.querySelector(".note-groups");
      expect(groups).not.toBeNull();
      expect([...container.querySelectorAll(".note-group")].every((group) => group.parentElement === groups)).toBe(true);
      // Newest first, as the core gives them: the first group is the first in the scrolling part.
      expect(groups?.firstElementChild?.getAttribute("aria-label")).toBe("Slack, 2");
      for (const fixed of [".note-head", ".note-banner", ".note-foot"]) {
        const part = container.querySelector(fixed);
        expect(part, fixed).not.toBeNull();
        expect(groups?.contains(part), fixed).toBe(false);
      }
    });

    it("is cut where half of the next row shows when there is more than fits (KD-115)", () => {
      const { container } = render(
        <NotificationList view={{ access: "allowed", quiet: false, groups: GROUPS }} actions={actions()} />,
      );
      // The shared rule for lists that grow (halfRow.ts), by group heads and notifications.
      const groups = container.querySelector(".note-groups");
      expect(groups?.classList.contains("half-row-list")).toBe(true);
      expect(groups?.querySelectorAll(".note-group-head, .note-item").length).toBeGreaterThan(2);
    });

    it("is never taller than the room the panel gives it, and the groups give way and scroll", () => {
      expect(rule(".note-list")).toContain("max-height: var(--panel-room, none)");
      const groups = rule(".note-groups");
      expect(groups).toContain("overflow-y: auto");
      expect(groups).toContain("min-height: 0");
      expect(groups).toContain("flex: 0 1 auto");
      // What stays keeps its height; a group is never squeezed.
      expect(rule(".note-list > :not(.note-groups)")).toContain("flex: none");
      expect(rule(".note-groups > .note-group")).toContain("flex: none");
      // The More apps list's bar: 3 px, in the tertiary ink.
      expect(rule(".note-groups::-webkit-scrollbar")).toContain("width: 3px");
      expect(rule(".note-groups::-webkit-scrollbar-thumb")).toContain("background: var(--kd-ink-tertiary)");
    });

    it("has no scrolling part when nothing is listed", () => {
      const { container } = render(
        <NotificationList view={{ access: "allowed", quiet: false, groups: [] }} actions={actions()} />,
      );
      expect(container.querySelector(".note-groups")).toBeNull();
    });
  });

  describe("the keyboard (KD-086)", () => {
    const THREE: ListView["groups"] = [
      ...GROUPS,
      {
        app: "Mail",
        source: null,
        items: [{ key: { from: "windows", id: 4 }, title: "Invoice", body: "", age: "1 h" }],
      },
    ];
    const view = (groups: ListView["groups"]): ListView => ({ access: "allowed", quiet: false, groups });

    it("opened from the keyboard, the first control takes the focus", () => {
      render(<NotificationList view={view(GROUPS)} actions={actions()} takeFocus />);
      expect(document.activeElement).toBe(screen.getByRole("switch"));
    });

    it("where the switch can't be used, the first group's X takes it", () => {
      render(<NotificationList view={view(GROUPS)} actions={{ ...actions(), setQuiet: undefined }} takeFocus />);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Dismiss Slack" }));
    });

    it("opened with the mouse, nothing takes the focus", () => {
      const { container } = render(<NotificationList view={view(GROUPS)} actions={actions()} />);
      expect(container.contains(document.activeElement)).toBe(false);
    });

    it("takes it once: what fills in later does not move it", () => {
      const told = actions();
      const { rerender } = render(<NotificationList view={view(GROUPS.slice(1))} actions={told} takeFocus />);
      screen.getByRole("button", { name: "Dismiss Timer" }).focus();
      rerender(<NotificationList view={view(GROUPS)} actions={told} takeFocus />);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Dismiss Timer" }));
    });

    it("after a group is dismissed with its X, the next group's X has the focus", () => {
      const told = actions();
      const { rerender } = render(<NotificationList view={view(THREE)} actions={told} />);
      const close = screen.getByRole("button", { name: "Dismiss Timer" });
      close.focus();
      fireEvent.click(close);
      // Windows has not answered yet: the group is still listed and keeps the focus.
      rerender(<NotificationList view={view(THREE)} actions={told} />);
      expect(document.activeElement).toBe(close);
      // It is gone: Mail came after it.
      rerender(<NotificationList view={view([THREE[0], THREE[2]] as ListView["groups"])} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Dismiss Mail" }));
    });

    it("after the last group in the list is dismissed, the one before it has the focus", () => {
      const told = actions();
      const { rerender } = render(<NotificationList view={view(THREE)} actions={told} />);
      const close = screen.getByRole("button", { name: "Dismiss Mail" });
      close.focus();
      fireEvent.click(close);
      rerender(<NotificationList view={view(GROUPS)} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Dismiss Timer" }));
    });

    it("when no group is left, the switch has the focus, never the page", () => {
      const told = actions();
      const { rerender } = render(<NotificationList view={view(GROUPS.slice(0, 1))} actions={told} />);
      const close = screen.getByRole("button", { name: "Dismiss Slack" });
      close.focus();
      fireEvent.click(close);
      rerender(<NotificationList view={view([])} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("switch"));
    });

    it("Clear all leaves the focus on the switch", () => {
      const told = actions();
      const { rerender } = render(<NotificationList view={view(GROUPS)} actions={told} />);
      const clear = screen.getByRole("button", { name: "Clear all" });
      clear.focus();
      fireEvent.click(clear);
      rerender(<NotificationList view={view([])} actions={told} />);
      expect(document.activeElement).toBe(screen.getByRole("switch"));
    });

    it("with nothing left to take it, the list itself holds it", () => {
      const told = { ...actions(), setQuiet: undefined };
      const { container, rerender } = render(<NotificationList view={view(GROUPS.slice(0, 1))} actions={told} />);
      const close = screen.getByRole("button", { name: "Dismiss Slack" });
      close.focus();
      fireEvent.click(close);
      rerender(<NotificationList view={view([])} actions={told} />);
      expect(document.activeElement).toBe(container.querySelector(".note-list"));
      expect(document.activeElement).not.toBe(document.body);
    });

    it("a list that only changed moves no focus", () => {
      const told = actions();
      const { container, rerender } = render(<NotificationList view={view(THREE)} actions={told} />);
      // One of Kaleo's own went by itself: nobody dismissed anything here.
      rerender(<NotificationList view={view(GROUPS)} actions={told} />);
      expect(container.contains(document.activeElement)).toBe(false);
    });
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
    stays: false,
    rows: [],
    locale: "en-GB",
    hour12: false,
  };
  /** An alarm that rings: set for half past seven, local time. */
  const ALARM: Note = {
    id: 9,
    source: "alarm",
    title: "Stand-up",
    body: "",
    atMs: new Date(2026, 11, 22, 7, 30).getTime(),
    actions: [
      { label: "Snooze", id: "snooze" },
      { label: "Stop", id: "stop" },
    ],
    stays: true,
    rows: [],
    locale: "en-GB",
    hour12: false,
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

  it("an alarm's toast stays while it rings: no time, no close, Snooze and Stop", () => {
    const calls = told();
    render(<Toast note={ALARM} actions={calls} />);
    // Announced at once, not when the reader is next idle.
    const toast = screen.getByRole("alert");
    expect(within(toast).getByText("Alarm")).toBeTruthy();
    expect(within(toast).getByText("Ringing")).toBeTruthy();
    expect(within(toast).getByText("Stand-up")).toBeTruthy();
    expect(within(toast).getByText("Set for 07:30.")).toBeTruthy();
    // Its time never runs out, and the pointer on it changes nothing.
    act(() => {
      vi.advanceTimersByTime(10 * TOAST_MS);
    });
    expect(calls.done).not.toHaveBeenCalled();
    fireEvent.pointerEnter(toast);
    expect(within(toast).queryByText("Kept open")).toBeNull();
    expect(within(toast).queryByRole("button", { name: "Close" })).toBeNull();
    expect(toast.querySelector(".note-toast-time")).toBeNull();
    // Its two buttons answer with their ids.
    fireEvent.click(within(toast).getByRole("button", { name: "Snooze" }));
    fireEvent.click(within(toast).getByRole("button", { name: "Stop" }));
    expect(calls.act.mock.calls).toEqual([
      [9, "snooze"],
      [9, "stop"],
    ]);
    expect(calls.dismiss).not.toHaveBeenCalled();
  });

  // KD-173: Windows' regional format, not the language of the page.
  it.each([
    ["en-US", true, "7:30 AM", "4:05 PM"],
    ["en-US", false, "07:30", "16:05"],
    ["de-DE", false, "07:30", "16:05"],
    ["en-GB", true, "7:30 am", "4:05 pm"],
    ["da-DK", false, "07.30", "16.05"],
  ])("writes times as the clock tile does in %s (12 hours: %s)", (locale, hour12, morning, afternoon) => {
    const region = { locale, hour12 };
    const plain = (text: string | null | undefined) => text?.replace(/\s/g, " ");
    const { container } = render(<Toast note={{ ...ALARM, ...region }} actions={told()} />);
    expect(plain(container.querySelector(".note-body")?.textContent)).toBe(`Set for ${morning}.`);
    const at = (hour: number, minute: number) => new Date(2026, 11, 22, hour, minute).getTime();
    const rows = [
      { label: "Stand-up", atMs: at(7, 30) },
      { label: "", atMs: at(16, 5) },
    ];
    expect(missedLines(rows, region).map(plain)).toEqual([`Stand-up, ${morning}`, `Alarm, ${afternoon}`]);
  });

  it("missed alarms are one toast that lists them, with one Dismiss for all", () => {
    const calls = told();
    const at = (hour: number, minute: number) => new Date(2026, 11, 22, hour, minute).getTime();
    const missed: Note = {
      id: 12,
      source: "alarm",
      title: "2 missed alarms",
      body: "",
      atMs: at(7, 30),
      actions: [{ label: "Dismiss", id: "dismiss" }],
      stays: true,
      rows: [
        { label: "Stand-up", atMs: at(7, 30) },
        { label: "", atMs: at(8, 15) },
      ],
      locale: "en-GB",
      hour12: false,
    };
    render(<Toast note={missed} actions={calls} />);
    // Told when the reader is next idle: nothing rings.
    const toast = screen.getByRole("status");
    expect(within(toast).getByText("2 missed alarms")).toBeTruthy();
    expect(within(toast).getByText("Stand-up, 07:30")).toBeTruthy();
    expect(within(toast).getByText("Alarm, 08:15")).toBeTruthy();
    expect(within(toast).queryByText("Ringing")).toBeNull();
    // It stays: no time, no close.
    act(() => {
      vi.advanceTimersByTime(10 * TOAST_MS);
    });
    expect(calls.done).not.toHaveBeenCalled();
    expect(toast.querySelector(".note-toast-time")).toBeNull();
    expect(within(toast).getAllByRole("button")).toHaveLength(1);
    fireEvent.click(within(toast).getByRole("button", { name: "Dismiss" }));
    expect(calls.dismiss).toHaveBeenCalledWith(12);
    // One alarm reads as a sentence; more than four are counted.
    expect(missedLines([{ label: "Tea", atMs: at(16, 20) }], missed)).toEqual(["Tea, set for 16:20."]);
    expect(missedLines([{ label: "", atMs: at(16, 20) }], missed)).toEqual(["Set for 16:20."]);
    const six = Array.from({ length: 6 }, (_, each) => ({ label: `A${String(each)}`, atMs: at(9, each) }));
    expect(missedLines(six, missed)).toHaveLength(5);
    expect(missedLines(six, missed).at(-1)).toBe("and 2 more");
  });

  // The orchestrator, 25 Dec: a toast about a Scene showed the license key's icon.
  it("about a Scene shows that Scene's icon, and Kaleo's key for anything else of its own", () => {
    const icon = (scene?: SceneName) => {
      const note: Note = { id: 8, source: "trial", title: "On", body: "", atMs: 0, actions: [], stays: false, rows: [], locale: "en-GB", hour12: false };
      const { container, unmount } = render(<Toast note={scene ? { ...note, scene } : note} actions={told()} />);
      const drawn = container.querySelector(".kd-icon");
      const name = drawn?.getAttribute("data-icon");
      // An icon the toast's page hasn't loaded would be an empty square.
      expect(drawn?.childElementCount, name ?? "").toBeGreaterThan(0);
      unmount();
      return name;
    };
    const scenes = Object.keys(SCENE_ICON) as SceneName[];
    expect(new Set(scenes.map((scene) => icon(scene))).size).toBe(7);
    expect(scenes.map((scene) => icon(scene))).not.toContain("key");
    expect(icon("game")).toBe("gamepad");
    expect(icon()).toBe("key");
  });

  describe("with a second question (two things to ask at one moment)", () => {
    const BOTH: Note = {
      id: 7,
      source: "trial",
      title: "Alt+0 goes back to your desktop.",
      body: "",
      atMs: 0,
      actions: [
        { label: "Go back", id: "scene-back" },
        { label: "Turn these keys off", id: "scene-keys-off" },
      ],
      stays: false,
      rows: [],
      locale: "en-GB",
      hour12: false,
      more: {
        title: "Keep this wallpaper?",
        body: "It came with the Scene.",
        actions: [
          { label: "Keep it", id: "wallpaper-keep" },
          { label: "Change it", id: "wallpaper-change" },
        ],
      },
    };

    it("is one toast: the first part, then the second with its own line and buttons", () => {
      const { container } = render(<Toast note={BOTH} actions={told()} />);
      expect(container.querySelectorAll(".note-toast")).toHaveLength(1);
      expect([...container.querySelectorAll(".note-title")].map((title) => title.textContent)).toEqual([
        "Alt+0 goes back to your desktop.",
        "Keep this wallpaper?",
      ]);
      // An empty line draws nothing: only the second part has one.
      expect([...container.querySelectorAll(".note-body")].map((body) => body.textContent)).toEqual([
        "It came with the Scene.",
      ]);
      expect(screen.getAllByRole("button").map((button) => button.textContent)).toEqual([
        "Go back",
        "Turn these keys off",
        "Keep it",
        "Change it",
      ]);
      // The second part stands under the first one's buttons, in the toast.
      const more = container.querySelector(".note-toast-more");
      expect(more?.previousElementSibling?.className).toBe("note-toast-actions");
      expect(more?.querySelectorAll(".note-toast-button")).toHaveLength(2);
    });

    it("each button tells its own id for the same note", () => {
      const calls = told();
      render(<Toast note={BOTH} actions={calls} />);
      fireEvent.click(screen.getByRole("button", { name: "Change it" }));
      expect(calls.act).toHaveBeenLastCalledWith(7, "wallpaper-change");
      fireEvent.click(screen.getByRole("button", { name: "Go back" }));
      expect(calls.act).toHaveBeenLastCalledWith(7, "scene-back");
      expect(calls.dismiss).not.toHaveBeenCalled();
    });

    it("stays twice as long as a toast with one question, at least 12 seconds", () => {
      vi.useFakeTimers();
      try {
        const calls = told();
        render(<Toast note={BOTH} actions={calls} />);
        act(() => {
          vi.advanceTimersByTime(TOAST_MS + 1);
        });
        expect(calls.done).not.toHaveBeenCalled();
        act(() => {
          vi.advanceTimersByTime(TWO_QUESTIONS_MS - TOAST_MS - 2);
        });
        expect(calls.done).not.toHaveBeenCalled();
        act(() => {
          vi.advanceTimersByTime(2);
        });
        expect(calls.done).toHaveBeenCalledWith(7);
        expect(TWO_QUESTIONS_MS).toBeGreaterThanOrEqual(12_000);
      } finally {
        vi.useRealTimers();
      }
    });

    it("never goes while the keyboard is on one of its buttons, nor while the pointer is on it", () => {
      vi.useFakeTimers();
      try {
        const calls = told();
        const { container } = render(<Toast note={BOTH} actions={calls} />);
        const toast = container.querySelector(".note-toast");
        if (!toast) throw new Error("no toast");
        const [first, second] = screen.getAllByRole("button");
        if (!first || !second) throw new Error("no buttons");
        // The keyboard comes onto a button, and moves to the next one.
        fireEvent.focus(first);
        act(() => {
          vi.advanceTimersByTime(10 * TWO_QUESTIONS_MS);
        });
        fireEvent.blur(first, { relatedTarget: second });
        fireEvent.focus(second);
        act(() => {
          vi.advanceTimersByTime(10 * TWO_QUESTIONS_MS);
        });
        expect(calls.done).not.toHaveBeenCalled();
        // The pointer comes onto it as the keyboard leaves: it still stays.
        fireEvent.pointerEnter(toast);
        fireEvent.blur(second, { relatedTarget: null });
        act(() => {
          vi.advanceTimersByTime(10 * TWO_QUESTIONS_MS);
        });
        expect(calls.done).not.toHaveBeenCalled();
        // Neither on it: its whole time starts again, and then it goes.
        fireEvent.pointerLeave(toast);
        act(() => {
          vi.advanceTimersByTime(TWO_QUESTIONS_MS - 1);
        });
        expect(calls.done).not.toHaveBeenCalled();
        act(() => {
          vi.advanceTimersByTime(1);
        });
        expect(calls.done).toHaveBeenCalledTimes(1);
      } finally {
        vi.useRealTimers();
      }
    });

    it("a toast with one question keeps its six seconds, and the keyboard holds it too", () => {
      vi.useFakeTimers();
      try {
        const calls = told();
        render(<Toast note={NOTE} actions={calls} />);
        const [button] = screen.getAllByRole("button");
        if (!button) throw new Error("no button");
        fireEvent.focus(button);
        act(() => {
          vi.advanceTimersByTime(10 * TOAST_MS);
        });
        expect(calls.done).not.toHaveBeenCalled();
        fireEvent.blur(button, { relatedTarget: null });
        act(() => {
          vi.advanceTimersByTime(TOAST_MS);
        });
        expect(calls.done).toHaveBeenCalledTimes(1);
      } finally {
        vi.useRealTimers();
      }
    });

    it("a toast without one has no second part", () => {
      const { container } = render(<Toast note={NOTE} actions={told()} />);
      expect(container.querySelector(".note-toast-more")).toBeNull();
    });
  });

  describe("in its window", () => {
    function core(first: Note | null = null) {
      let show: ((note: Note | null) => void) | null = null;
      const mouse = sensor();
      const toast = {
        read: vi.fn(() => Promise.resolve(first)),
        listen: vi.fn((next: (note: Note | null) => void) => {
          show = next;
          return Promise.resolve(() => undefined);
        }),
        act: vi.fn(() => Promise.resolve()),
        dismiss: vi.fn(() => Promise.resolve()),
        done: vi.fn(() => Promise.resolve()),
        surface: vi.fn<ToastCore["surface"]>(() => Promise.resolve()),
        onInput: mouse.onInput,
        leave: vi.fn(() => Promise.resolve()),
      } satisfies ToastCore;
      return {
        toast,
        mouse,
        show: (note: Note | null) => {
          act(() => {
            show?.(note);
          });
        },
      };
    }
    const settle = async () => {
      await act(async () => {
        await Promise.resolve();
        await Promise.resolve();
      });
    };

    it("asks for the look it was told before it listened (KD-571)", async () => {
      const { toast, show } = core();
      let there: () => void = () => undefined;
      const onLook = () =>
        new Promise<() => void>((resolve) => {
          there = () => {
            resolve(() => undefined);
          };
        });
      const { container } = render(
        <ToastWindow core={{ ...toast, onLook, getLook: () => Promise.resolve({ dark: false, guard: 0 }) }} />,
      );
      await settle();
      show(NOTE);
      const stage = container.querySelector(".note-toast-stage");
      expect(stage?.getAttribute("data-tone")).toBeNull();
      there();
      await settle();
      await settle();
      expect(stage?.getAttribute("data-tone")).toBe("light");
    });

    it("takes its tone from what is behind it, as the core tells it, and says when it has drawn it", async () => {
      // KD-070: over a light window the toast kept the dock's dark tone,
      // pale words on pale glass.
      const frames: FrameRequestCallback[] = [];
      vi.spyOn(window, "requestAnimationFrame").mockImplementation((run) => frames.push(run));
      const { toast, show } = core();
      let tell: ((look: GlassLook) => void) | undefined;
      const lookDrawn = vi.fn(() => Promise.resolve());
      const { container } = render(
        <ToastWindow
          core={{
            ...toast,
            onLook: (listener) => {
              tell = listener;
              return Promise.resolve(() => undefined);
            },
            lookDrawn,
          }}
        />,
      );
      await settle();
      const stage = container.querySelector(".note-toast-stage");
      // Told nothing yet: the page keeps the tone its window was given.
      expect(stage?.getAttribute("data-tone")).toBeNull();
      show(NOTE);
      act(() => {
        tell?.({ dark: false, guard: 0 });
      });
      expect(stage?.getAttribute("data-tone")).toBe("light");
      expect(stage?.hasAttribute("data-guarded")).toBe(false);
      // The core hears only after the frame that carries the look: the
      // window shows once it has.
      expect(lookDrawn).not.toHaveBeenCalled();
      act(() => {
        frames.splice(0).forEach((run) => {
          run(0);
        });
      });
      expect(lookDrawn).toHaveBeenCalledTimes(1);
      // A dark window comes under it while it shows, a mixed one after.
      act(() => {
        tell?.({ dark: true, guard: 62 });
      });
      expect(stage?.getAttribute("data-tone")).toBe("dark");
      expect(stage?.hasAttribute("data-guarded")).toBe(true);
      expect(stage?.getAttribute("style")).toContain("--kd-guard: 62%");
      act(() => {
        frames.splice(0).forEach((run) => {
          run(0);
        });
      });
      expect(lookDrawn).toHaveBeenCalledTimes(2);
    });

    beforeEach(() => {
      // jsdom lays nothing out: the toast is 360 x 140 at (32, 108).
      vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function box(this: HTMLElement) {
        return this.classList.contains("note-toast-place") ? new DOMRect(32, 108, 360, 140) : new DOMRect();
      });
    });

    afterEach(() => {
      vi.restoreAllMocks();
    });

    it("shows the toast the core has, and gives the core its box to take the pointer on", async () => {
      const { toast, show } = core(ALARM);
      render(<ToastWindow core={toast} />);
      await settle();
      expect(screen.getByRole("alert")).toBeTruthy();
      const [parts, resting] = toast.surface.mock.calls.at(-1) ?? [[], false];
      expect(resting).toBe(true);
      // All of it within the box, none of it in the round corners.
      const inside = (x: number, y: number) =>
        parts.some((part) => x >= part.x && x < part.x + part.width && y >= part.y && y < part.y + part.height);
      expect(inside(212, 178)).toBe(true);
      expect(inside(32, 178)).toBe(true);
      expect(inside(391, 178)).toBe(true);
      expect(inside(33, 109)).toBe(false);
      expect(inside(31, 178)).toBe(false);
      expect(inside(392, 178)).toBe(false);
      expect(inside(212, 248)).toBe(false);
      // The ring ends: the box is given up at once, and the toast fades out.
      show(null);
      // Still drawn (not resting) until it has faded: the window stays that long.
      expect(toast.surface).toHaveBeenLastCalledWith([], false);
      expect(document.querySelector(".note-toast-place")?.getAttribute("data-leaving")).toBe("true");
      act(() => {
        vi.advanceTimersByTime(LEAVE_MS);
      });
      expect(document.querySelector(".note-toast-place")).toBeNull();
      expect(toast.surface).toHaveBeenLastCalledWith([], true);
    });

    it("a click the core tells presses the button it began on", async () => {
      const { toast, mouse } = core(ALARM);
      render(<ToastWindow core={toast} />);
      await settle();
      const stop = screen.getByRole("button", { name: "Stop" });
      const snooze = screen.getByRole("button", { name: "Snooze" });
      const found = at((x) => (x < 200 ? snooze : stop));
      mouse.move(300, 220);
      expect(stop.hasAttribute("data-hover")).toBe(true);
      mouse.click(300, 220);
      expect(toast.act.mock.calls).toEqual([[9, "stop"]]);
      // Down on one, up on the other: neither.
      mouse.say("press", { x: 100, y: 220 });
      expect(snooze.hasAttribute("data-press")).toBe(true);
      mouse.say("release", { x: 300, y: 220 });
      expect(toast.act).toHaveBeenCalledTimes(1);
      mouse.leave();
      expect(stop.hasAttribute("data-hover")).toBe(false);
      found.restore();
    });

    it("the pointer on a toast keeps it open, as the core tells it", async () => {
      const { toast, mouse, show } = core();
      render(<ToastWindow core={toast} />);
      await settle();
      expect(toast.surface).toHaveBeenLastCalledWith([], true);
      show(NOTE);
      mouse.move(200, 150);
      expect(screen.getByText("Kept open")).toBeTruthy();
      act(() => {
        vi.advanceTimersByTime(2 * TOAST_MS);
      });
      expect(toast.done).not.toHaveBeenCalled();
      mouse.leave();
      act(() => {
        vi.advanceTimersByTime(TOAST_MS);
      });
      expect(toast.done).toHaveBeenCalledWith(4);
    });

    it("the keyboard, sent to it, lands on its first button, and Esc sends it back", async () => {
      const { toast } = core(ALARM);
      render(<ToastWindow core={toast} />);
      await settle();
      fireEvent.focus(window);
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Snooze" }));
      fireEvent.keyDown(screen.getByRole("button", { name: "Snooze" }), { key: "Escape" });
      expect(toast.leave).toHaveBeenCalledTimes(1);
    });
  });

  it("a rounded box is cut into rectangles that are never outside it", () => {
    const box = { x: 32.5, y: 108, width: 360, height: 140 };
    const parts = boxParts(box, 20);
    for (const part of parts) {
      expect(part.x).toBeGreaterThanOrEqual(box.x);
      expect(part.x + part.width).toBeLessThanOrEqual(box.x + box.width);
      expect(part.y).toBeGreaterThanOrEqual(box.y);
      expect(part.y + part.height).toBeLessThanOrEqual(box.y + box.height);
      // Each corner of each rectangle is inside the rounded shape.
      for (const [x, y] of [
        [part.x, part.y],
        [part.x + part.width, part.y],
        [part.x, part.y + part.height],
        [part.x + part.width, part.y + part.height],
      ] as const) {
        const cx = Math.min(Math.max(x, box.x + 20), box.x + box.width - 20);
        const cy = Math.min(Math.max(y, box.y + 20), box.y + box.height - 20);
        expect((x - cx) ** 2 + (y - cy) ** 2).toBeLessThanOrEqual(20 ** 2 + 1e-6);
      }
    }
    // The straight middle is one rectangle, the full width less the half pixel.
    const widest = parts.reduce((a, b) => (b.width > a.width ? b : a));
    expect(widest.width).toBe(359);
    expect(widest.height).toBeGreaterThanOrEqual(100);
    // 140 rows in all, none left out.
    expect(parts.reduce((sum, part) => sum + part.height, 0)).toBe(140);
    expect(boxParts({ x: 0, y: 0, width: 0, height: 10 }, 4)).toEqual([]);
  });
});
