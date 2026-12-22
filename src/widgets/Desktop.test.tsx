import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeAll, describe, expect, it, vi } from "vitest";
import type { WidgetsView } from "../ipc/bindings";
import type { WidgetsCore } from "../ipc/core";
import { Desktop } from "./Desktop";
import { quietOnlineCore } from "./online/quiet";

const base: WidgetsView = {
  items: [{ id: 1, kind: "date", size: "M", x: 600, y: 24 }],
  calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
  dock: [],
  held: [],
  waiting: [],
};

function fakeCore(view: WidgetsView) {
  let listener: ((next: WidgetsView | null) => void) | null = null;
  const core = {
    getWidgets: vi.fn(() => Promise.resolve(view)),
    onWidgets: vi.fn((next: (view: WidgetsView | null) => void) => {
      listener = next;
      return Promise.resolve(() => undefined);
    }),
    drawn: vi.fn(() => Promise.resolve()),
    dragging: vi.fn(() => Promise.resolve()),
    move: vi.fn(() => Promise.resolve()),
    openMenu: vi.fn(() => Promise.resolve()),
    readMemory: vi.fn(() => Promise.resolve(null)),
    readCpu: vi.fn(() => Promise.resolve(null)),
    readBattery: vi.fn(() => Promise.resolve(null)),
    openBatterySaver: vi.fn(),
    keepAwake: {
      read: vi.fn(() => new Promise<never>(() => undefined)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      start: vi.fn(),
      stop: vi.fn(),
      setSwitches: vi.fn(),
    },
    recycleBin: {
      read: vi.fn(() => Promise.resolve(null)),
      open: vi.fn(),
      empty: vi.fn(),
    },
    nowPlaying: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      press: vi.fn(),
      readSound: vi.fn(() => Promise.resolve(null)),
      listenSound: vi.fn(() => Promise.resolve(() => undefined)),
      setMuted: vi.fn(),
    },
    weather: {
      read: vi.fn(() => Promise.resolve(null)),
      search: vi.fn(() => Promise.resolve([])),
      takeKeyboard: vi.fn(),
    },
    agenda: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      connect: vi.fn(() => Promise.resolve(null)),
      paste: vi.fn(() => Promise.resolve(null)),
      remove: vi.fn(() => Promise.resolve()),
      takeKeyboard: vi.fn(),
    },
    online: quietOnlineCore,
    local: {
      takeKeyboard: vi.fn(),
      searchCities: vi.fn(() => Promise.resolve([])),
      copyText: vi.fn(() => Promise.resolve()),
    },
  } satisfies WidgetsCore;
  return {
    core,
    publish: (next: WidgetsView) => {
      listener?.(next);
    },
  };
}

async function mounted(view: WidgetsView = base) {
  const fake = fakeCore(view);
  render(<Desktop core={fake.core} />);
  await act(async () => {
    await Promise.resolve();
  });
  return fake;
}

beforeAll(() => {
  // jsdom has no pointer capture.
  HTMLElement.prototype.setPointerCapture = () => undefined;
});

describe("Desktop widgets", () => {
  it("draws each widget at its place", async () => {
    await mounted();
    const widget = screen.getByRole("group", { name: "Date widget" });
    expect(widget.dataset.size).toBe("M");
    expect(widget.style.left).toBe("600px");
    expect(widget.style.top).toBe("24px");
  });

  it("a press that hardly moves is not a drag", async () => {
    const { core } = await mounted();
    const widget = screen.getByRole("group", { name: "Date widget" });
    fireEvent.pointerDown(widget, { pointerId: 1, button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(widget, { pointerId: 1, clientX: 12, clientY: 11 });
    fireEvent.pointerUp(widget, { pointerId: 1, clientX: 12, clientY: 11 });
    expect(core.dragging).not.toHaveBeenCalled();
    expect(core.move).not.toHaveBeenCalled();
  });

  it("drags, drops where it let go and keeps it there until the core answers", async () => {
    const fake = await mounted();
    const widget = screen.getByRole("group", { name: "Date widget" });
    fireEvent.pointerDown(widget, { pointerId: 1, button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(widget, { pointerId: 1, clientX: 60, clientY: 90 });
    expect(fake.core.dragging).toHaveBeenCalledWith(true);
    expect(widget.dataset.dragging).toBe("");
    expect(widget.style.transform).toBe("translate(50px, 80px)");
    fireEvent.pointerUp(widget, { pointerId: 1, clientX: 60, clientY: 90 });
    expect(fake.core.move).toHaveBeenCalledWith(1, 650, 104);
    expect(widget.style.left).toBe("650px");
    expect(widget.style.transform).toBe("");
    // The core clamps it: its answer wins.
    act(() => {
      fake.publish({ ...base, items: [{ id: 1, kind: "date", size: "M", x: 640, y: 104 }] });
    });
    expect(widget.style.left).toBe("640px");
  });

  it("a cancelled drag gives the clip back", async () => {
    const { core } = await mounted();
    const widget = screen.getByRole("group", { name: "Date widget" });
    fireEvent.pointerDown(widget, { pointerId: 1, button: 0, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(widget, { pointerId: 1, clientX: 60, clientY: 10 });
    fireEvent.pointerCancel(widget, { pointerId: 1 });
    expect(core.dragging.mock.calls).toEqual([[true], [false]]);
    expect(core.move).not.toHaveBeenCalled();
  });

  it("opens the widget menu on a right-click", async () => {
    const { core } = await mounted();
    fireEvent.contextMenu(screen.getByRole("group", { name: "Date widget" }));
    expect(core.openMenu).toHaveBeenCalledWith(1, false);
  });

  it("draws every size", async () => {
    await mounted({
      ...base,
      items: [
        { id: 1, kind: "date", size: "S", x: 0, y: 0 },
        { id: 2, kind: "date", size: "M", x: 200, y: 0 },
        { id: 3, kind: "date", size: "L", x: 0, y: 200 },
      ],
    });
    const sizes = screen.getAllByRole("group", { name: "Date widget" }).map((each) => each.dataset.size);
    expect(sizes).toEqual(["S", "M", "L"]);
    expect(screen.getByText(/days? left this year|the last day of the year/)).toBeTruthy();
  });
});

it("keeps what a widget held back or waiting for room chose, and forgets a removed one's", async () => {
  window.localStorage.setItem("kaleo.online.2", '{"site":"held"}');
  window.localStorage.setItem("kaleo.online.3", '{"site":"removed"}');
  window.localStorage.setItem("kaleo.online.4", '{"site":"waiting"}');
  await mounted({ ...base, held: [2], waiting: [{ id: 4, kind: "githubChecks", size: "M" }] });
  expect(window.localStorage.getItem("kaleo.online.4")).toBe('{"site":"waiting"}');
  expect(window.localStorage.getItem("kaleo.online.2")).toBe('{"site":"held"}');
  expect(window.localStorage.getItem("kaleo.online.3")).toBeNull();
  window.localStorage.clear();
});
