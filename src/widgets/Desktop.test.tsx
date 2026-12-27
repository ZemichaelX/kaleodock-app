import { readFileSync } from "node:fs";
import { act, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { sendFaults } from "../fault/tell";
import type { IconBehind, CpuView, WidgetKind, WidgetsView } from "../ipc/bindings";
import type { WidgetsCore } from "../ipc/core";
import { sampleCore } from "../library/sample";
import { Desktop } from "./Desktop";
import { focusWidgets, fresh, isFocusKey, runningEntry, save, start } from "./focus";
import newer from "./fixtures/newer-settings.json";
import { alarmStore } from "./local/alarms";
import type { AlarmAnswer, LocalCore } from "./local/core";
import type { LocalKind } from "./local/registry";
import { LOCAL, worksUnseen } from "./local/registry";
import { TAKEN_OUT } from "./local/saved";
import type { Unsaved } from "./local/saved";
import { useAll } from "./local/store";
import { ONLINE_NAMES } from "./online/kinds";
import { quietOnlineCore } from "./online/quiet";

const cpuView: CpuView = {
  percent: 24,
  cores: [42, 18],
  coresPerBar: 1,
  coreCount: 2,
  peak: { percent: 42, core: 0 },
  mhz: 3600,
  gpu: null,
  top: null,
  memoryInUseMb: 10035,
  memoryInstalledMb: 16384,
  memoryPercent: 61,
  history: [10, 20],
};

const base: WidgetsView = {
  items: [{ id: 1, kind: "date", size: "M", x: 600, y: 24 }],
  calendar: { locale: "en-GB", firstDay: 0, firstWeek: 2, hour12: false },
  dock: [],
  held: [],
  waiting: [],
  away: [], takenOut: [],
  forget: true,
};

function fakeCore(view: WidgetsView) {
  let listener: ((next: WidgetsView | null) => void) | null = null;
  let keys: ((id: number) => void) | null = null;
  let unsaved: ((next: Unsaved | null) => void) | null = null;
  const core = {
    getWidgets: vi.fn(() => Promise.resolve(view)),
    onWidgets: vi.fn((next: (view: WidgetsView | null) => void) => {
      listener = next;
      return Promise.resolve(() => undefined);
    }),
    getUnsaved: vi.fn((): Promise<Unsaved | null> => Promise.resolve({ keys: [], full: false })),
    onUnsaved: vi.fn((next: (view: Unsaved | null) => void) => {
      unsaved = next;
      return Promise.resolve(() => undefined);
    }),
    drawn: vi.fn<WidgetsCore["drawn"]>(() => Promise.resolve()),
    dragging: vi.fn(() => Promise.resolve()),
    move: vi.fn(() => Promise.resolve()),
    openMenu: vi.fn(() => Promise.resolve()),
    onKeysToWidget: vi.fn((next: (id: number) => void) => {
      keys = next;
      return Promise.resolve(() => undefined);
    }),
    keysOn: vi.fn(() => Promise.resolve()),
    returnKeyboard: vi.fn(() => Promise.resolve()),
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
      read: vi.fn(() => Promise.resolve({ value: null, updatedMs: 0, health: "waiting" as const, nextMs: 0 })),
      backOnline: vi.fn(() => Promise.resolve()),
      search: vi.fn(() => Promise.resolve([])),
      takeKeyboard: vi.fn(),
    },
    agenda: {
      read: vi.fn(() => Promise.resolve(null)),
      listen: vi.fn(() => Promise.resolve(() => undefined)),
      connect: vi.fn(() => Promise.resolve("notLoaded" as const)),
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
    /** What couldn't be written to the disk changed. */
    unsaved: (next: Unsaved) => {
      act(() => {
        unsaved?.(next);
      });
    },
    /** F6 brought the keyboard to widget `id`. */
    keysTo: (id: number) => {
      act(() => {
        keys?.(id);
      });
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

/** A desktop icon's name behind all of a widget. */
const NAME: IconBehind = { left: 0, top: 0, right: 164, bottom: 164, colour: [40, 40, 44], strength: 100, seen: null };

// KD-600: the window shows on the page's word alone, and is hidden until then.
describe("The page's word that the widgets are drawn", () => {
  let frames: Map<number, FrameRequestCallback>;
  const frame = () => {
    const due = [...frames.keys()];
    act(() => {
      due.forEach((id) => {
        // One taken back within the frame doesn't run, as in the browser.
        const run = frames.get(id);
        frames.delete(id);
        run?.(performance.now());
      });
    });
  };
  const wait = (ms: number) =>
    act(async () => {
      await vi.advanceTimersByTimeAsync(ms);
    });

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    frames = new Map();
    let last = 0;
    vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => {
      frames.set(++last, run);
      return last;
    });
    vi.stubGlobal("cancelAnimationFrame", (id: number) => frames.delete(id));
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("comes with the second frame, and the clock says nothing after it", async () => {
    const { core } = await mounted();
    frame();
    expect(core.drawn).not.toHaveBeenCalled();
    frame();
    expect(core.drawn).toHaveBeenCalledExactlyOnceWith(false);
    await wait(60_000);
    expect(core.drawn).toHaveBeenCalledOnce();
    expect(frames.size).toBe(0);
  });

  it("comes by the clock where a hidden window is given no frame", async () => {
    const { core } = await mounted();
    await wait(1900);
    expect(core.drawn).not.toHaveBeenCalled();
    await wait(200);
    expect(core.drawn).toHaveBeenCalledExactlyOnceWith(true);
    // Frames that come once the window shows say it no second time.
    frame();
    frame();
    await wait(60_000);
    expect(core.drawn).toHaveBeenCalledOnce();
  });

  it("comes by the clock too where the frames stop after the first", async () => {
    const { core } = await mounted();
    await wait(1900);
    frame();
    await wait(1900);
    expect(core.drawn).not.toHaveBeenCalled();
    await wait(200);
    expect(core.drawn).toHaveBeenCalledExactlyOnceWith(true);
  });

  it("isn't put off by a new view", async () => {
    const fake = await mounted();
    await wait(1500);
    fake.publish({ ...base });
    await wait(600);
    expect(fake.core.drawn).toHaveBeenCalledExactlyOnceWith(true);
  });

  it("never comes before the page has its widgets", async () => {
    const fake = fakeCore(base);
    let answer: (view: WidgetsView) => void = () => undefined;
    fake.core.getWidgets.mockReturnValue(
      new Promise<WidgetsView>((resolve) => {
        answer = resolve;
      }),
    );
    render(<Desktop core={fake.core} />);
    await wait(60_000);
    expect(fake.core.drawn).not.toHaveBeenCalled();
    answer(base);
    await wait(0);
    expect(screen.getByRole("group", { name: "Date widget" })).toBeTruthy();
    await wait(2100);
    expect(fake.core.drawn).toHaveBeenCalledExactlyOnceWith(true);
  });
});

describe("Desktop widgets", () => {
  it("draws each widget at its place", async () => {
    await mounted();
    const widget = screen.getByRole("group", { name: "Date widget" });
    expect(widget.dataset.size).toBe("M");
    expect(widget.style.left).toBe("600px");
    expect(widget.style.top).toBe("24px");
  });

  it("gives a widget the tone and the guard the core says it needs, and no other", async () => {
    const [date] = base.items;
    if (!date) throw new Error("no widget");
    const fake = await mounted({
      ...base,
      items: [date, { ...date, id: 2, x: 0, look: { dark: false, guard: 0 } }, { ...date, id: 3, y: 300, look: { dark: true, guard: 68 } }],
    });
    const [plain, light, guarded] = screen.getAllByRole("group", { name: "Date widget" });
    // As the desk is: nothing of its own.
    expect(plain?.dataset).not.toHaveProperty("tone");
    expect(plain?.dataset).not.toHaveProperty("guarded");
    expect(light?.dataset).toMatchObject({ tone: "light" });
    expect(light?.dataset).not.toHaveProperty("guarded");
    expect(guarded?.dataset).toMatchObject({ tone: "dark", guarded: "" });
    expect(guarded?.style.getPropertyValue("--kd-guard")).toBe("68%");
    expect(guarded?.dataset).not.toHaveProperty("named");
    // Where a desktop icon's name lies behind it, a line has a patch in the
    // glass's own colour (KD-462, KD-570), in the ink it has.
    act(() => {
      fake.publish({ ...base, items: [{ ...date, look: { dark: true, guard: 0, names: [NAME] } }] });
    });
    expect(screen.getByRole("group", { name: "Date widget" }).dataset).toMatchObject({ named: "" });
    expect(screen.getByRole("group", { name: "Date widget" }).dataset).not.toHaveProperty("help");
    // What draws them is there with it, and gone with it.
    expect(document.querySelectorAll(".kd-named")).toHaveLength(1);
    // Dropped where it reads, it is as the desk again.
    act(() => {
      fake.publish(base);
    });
    expect(document.querySelectorAll(".kd-named")).toHaveLength(0);
    const back = screen.getByRole("group", { name: "Date widget" });
    expect(back.dataset).not.toHaveProperty("tone");
  });

  it("puts crisp panels behind a widget's blocks of texts where a tone picked by hand needs them, and nothing where it doesn't (KD-484)", async () => {
    document.documentElement.setAttribute("data-asked", "");
    const [date] = base.items;
    if (!date) throw new Error("no widget");
    const fake = await mounted({ ...base, items: [{ ...date, look: { dark: false, guard: 30, help: 26, alone: [[16, 16, 90, 40]] } }] });
    const widget = () => screen.getByRole("group", { name: "Date widget" });
    expect(widget().dataset).toMatchObject({ help: "", patched: "", panels: "" });
    expect(widget().querySelectorAll(":scope > .kd-patches.kd-panels")).toHaveLength(1);
    // On Auto it is the soft patch, as it was, and at once.
    await act(async () => {
      document.documentElement.removeAttribute("data-asked");
      await Promise.resolve();
    });
    expect(widget().dataset).toMatchObject({ help: "", patched: "" });
    expect(widget().dataset).not.toHaveProperty("panels");
    expect(widget().querySelectorAll(":scope > .kd-patches")).toHaveLength(1);
    expect(document.querySelectorAll(".kd-panels")).toHaveLength(0);
    await act(async () => {
      document.documentElement.setAttribute("data-asked", "");
      await Promise.resolve();
    });
    expect(widget().querySelectorAll(":scope > .kd-panels")).toHaveLength(1);
    // A desktop icon's name is covered under them, and they stay.
    act(() => {
      fake.publish({ ...base, items: [{ ...date, look: { dark: false, guard: 30, help: 26, names: [NAME] } }] });
    });
    expect(widget().dataset).toMatchObject({ patched: "", panels: "", named: "" });
    expect([...widget().children].slice(-2).map((layer) => layer.className)).toEqual(["kd-named", "kd-patches kd-panels"]);
    // Its glass is enough.
    act(() => {
      fake.publish({ ...base, items: [{ ...date, look: { dark: true, guard: 20 } }] });
    });
    expect(widget().dataset).not.toHaveProperty("patched");
    expect(document.querySelectorAll(".kd-patches, .kd-named")).toHaveLength(0);
    document.documentElement.removeAttribute("data-asked");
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

  it("lines up with the widget it comes beside, before it is let go (KD-338)", async () => {
    vi.stubGlobal("innerWidth", 1920);
    vi.stubGlobal("innerHeight", 1032);
    const { core } = await mounted({
      ...base,
      items: [
        { id: 1, kind: "date", size: "M", x: 600, y: 24 },
        { id: 2, kind: "quickNote", size: "S", x: 600, y: 400 },
      ],
    });
    const widget = screen.getByRole("group", { name: "Date widget" });
    fireEvent.pointerDown(widget, { pointerId: 1, button: 0, clientX: 10, clientY: 10 });
    // 1 px over the note and 7 px to its left.
    fireEvent.pointerMove(widget, { pointerId: 1, clientX: 3, clientY: 10 + 213 });
    expect(widget.style.transform).toBe("translate(0px, 196px)");
    // The pointer still has it: away from the note it follows again.
    fireEvent.pointerMove(widget, { pointerId: 1, clientX: 60, clientY: 90 });
    expect(widget.style.transform).toBe("translate(50px, 80px)");
    fireEvent.pointerMove(widget, { pointerId: 1, clientX: 3, clientY: 10 + 213 });
    fireEvent.pointerUp(widget, { pointerId: 1, clientX: 3, clientY: 10 + 213 });
    expect(core.move).toHaveBeenCalledWith(1, 600, 400 - 16 - 164);
    vi.unstubAllGlobals();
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

  it("what couldn't be written is said on its own widget, once, until it is", async () => {
    const line = "Not saved yet. The disk is full.";
    const fake = await mounted({
      ...base,
      items: [
        { id: 2, kind: "quickNote", size: "S", x: 0, y: 0 },
        { id: 3, kind: "stickyNote", size: "S", x: 0, y: 0 },
        { id: 13, kind: "stickyNote", size: "S", x: 0, y: 0 },
      ],
    });
    const said = () => [...document.querySelectorAll(".kd-widget")].filter((card) => card.textContent.includes("Not saved yet")).map((card) => card.getAttribute("data-widget"));
    expect(said()).toEqual([]);
    // The notes are every Quick note's; a sticky note is its widget's alone.
    fake.unsaved({ keys: ["kd.notes.0", "kd.sticky.3"], full: true });
    expect(said()).toEqual(["2", "3"]);
    expect(screen.getAllByText(line)).toHaveLength(2);
    const [close] = screen.getAllByRole("button", { name: "Close" });
    if (close) fireEvent.click(close);
    expect(said()).toEqual(["3"]);
    // Still the same trouble: not said again.
    fake.unsaved({ keys: ["kd.notes.0"], full: true });
    expect(said()).toEqual([]);
    fake.unsaved({ keys: [], full: false });
    fake.unsaved({ keys: ["kd.notes.0"], full: false });
    expect(said()).toEqual(["2"]);
    expect(screen.getByRole("status").textContent).toBe("Not saved yet. Kaleo keeps trying.");
  });

  it("one widget that can't be drawn says so on its card, and the others stay", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const log = vi.fn();
    sendFaults(log);
    const [date] = base.items;
    if (!date) throw new Error("no widget");
    const fake = fakeCore({ ...base, items: [date, { id: 2, kind: "cpu", size: "S", x: 0, y: 0 }] });
    // Nothing a page can write.
    const odd = { ...cpuView, percent: Object.create(null) as number };
    fake.core.readCpu.mockResolvedValue(odd as never);
    render(<Desktop core={fake.core} />);
    const card = await screen.findByRole("group", { name: "CPU widget" });
    await within(card).findByText("This widget couldn’t be shown.");
    expect(within(card).getByText("CPU")).toBeTruthy();
    expect(screen.getByRole("group", { name: "Date widget" }).textContent).not.toBe("");
    expect(log).toHaveBeenCalledWith("cpu widget S", expect.stringMatching(/^TypeError: /));
    // It still moves and has its menu.
    fireEvent.contextMenu(card);
    expect(fake.core.openMenu).toHaveBeenCalledWith(2, false);
    fake.core.readCpu.mockResolvedValue(cpuView as never);
    fireEvent.click(within(card).getByRole("button", { name: "Try again" }));
    await waitFor(() => {
      expect(card.textContent).toContain("24");
    });
    sendFaults(null);
  });

  it("no kind can empty the desktop, not even with a region Intl refuses", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const kinds = [...Object.keys(LOCAL), ...Object.keys(ONLINE_NAMES), "date", "memory", "cpu", "recycleBin", "weather"] as WidgetKind[];
    const items = kinds.map((kind, at) => ({ id: at + 1, kind, size: "M" as const, x: 0, y: 0 }));
    const fake = fakeCore({ ...base, items, calendar: { ...base.calendar, locale: "de-DE_phoneb-u-ca-gregory" } });
    // With readings to write, as the library shows them.
    render(<Desktop core={{ ...fake.core, ...sampleCore, getWidgets: fake.core.getWidgets, onWidgets: fake.core.onWidgets, onKeysToWidget: fake.core.onKeysToWidget }} />);
    // The one that writes tokens gets no further. All kinds draw first, which
    // takes a busy PC more than waitFor's own second.
    await waitFor(
      () => {
        expect(screen.getByRole("group", { name: "Claude Code usage widget" }).textContent).toContain("couldn’t be shown");
      },
      { timeout: 30_000 },
    );
    expect(document.querySelectorAll(".kd-widget")).toHaveLength(kinds.length);
    expect(screen.getByRole("group", { name: "Date widget" }).textContent).not.toBe("");
  }, 40_000);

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

it("forgets nothing while the user's widgets can't be read", async () => {
  window.localStorage.setItem("kd.sticky.1", '{"text":"Call Sam"}');
  window.localStorage.setItem("kaleo.online.3", '{"site":"theirs"}');
  const { core } = fakeCore({ ...base, items: [], forget: false });
  render(<Desktop core={core} />);
  await act(async () => {
    await Promise.resolve();
  });
  expect(window.localStorage.getItem("kd.sticky.1")).toBe('{"text":"Call Sam"}');
  expect(window.localStorage.getItem("kaleo.online.3")).toBe('{"site":"theirs"}');
  window.localStorage.clear();
});

it("forgets nothing with a settings file from a newer version", async () => {
  // The core's own test makes this view from that file (src-tauri/src/ipc.rs).
  // Widget 5 is in a part of it that this version doesn't know.
  window.localStorage.setItem("kd.sticky.5", '{"text":"Call Sam"}');
  window.localStorage.setItem("kaleo.online.6", '{"site":"theirs"}');
  await mounted(newer.view as WidgetsView);
  expect(screen.getByRole("group", { name: "Date widget" })).toBeTruthy();
  expect(window.localStorage.getItem("kd.sticky.5")).toBe('{"text":"Call Sam"}');
  expect(window.localStorage.getItem("kaleo.online.6")).toBe('{"site":"theirs"}');
  // The same view of a file whose widgets are all known: they go.
  await mounted({ ...(newer.view as WidgetsView), forget: true });
  expect(window.localStorage.getItem("kd.sticky.5")).toBeNull();
  expect(window.localStorage.getItem("kaleo.online.6")).toBeNull();
  window.localStorage.clear();
});

describe("A widget that was only in the dock and is taken out of it (KD-417)", () => {
  // The dock has it: no place on the desktop, so it is drawn nowhere here.
  // Every Quick note has the same notes, and To-dos the same list: those
  // stay whatever is removed.
  const WHAT = [
    ["quickNote", "kd.notes.0", () => [{ id: 1, text: "Call Sam", items: [{ id: 1, text: "at noon", done: false }], edited: 1 }]],
    ["todos", "kd.todos.0", () => [{ id: 1, text: "Water the plants", due: "2026-12-30", doneAt: null }]],
    ["timer", "kd.timer.7", () => [{ id: 1, name: "Pasta", length: 600_000, since: Date.now(), left: 600_000 }]],
    ["alarm", "kd.alarms.7", () => ({ list: [{ id: 1, at: 420, days: [0, 1, 2, 3, 4, 5, 6], name: "Up", on: true, once: null }], stopped: 0, snoozed: null })],
  ] as const;
  const open = async (view: WidgetsView) => {
    const fake = fakeCore(view);
    const setRings = vi.fn<NonNullable<LocalCore["setRings"]>>(() => Promise.resolve());
    const page = render(<Desktop core={{ ...fake.core, local: { ...fake.core.local, setRings } }} />);
    await act(async () => {
      await Promise.resolve();
    });
    const show = (next: WidgetsView) => {
      act(() => {
        fake.publish(next);
      });
    };
    return { ...page, setRings, show };
  };
  afterEach(() => {
    window.localStorage.clear();
  });

  for (const [kind, key, what] of WHAT) {
    const is = { id: 7, kind, size: "M" } as const;
    const gone = { id: 7, kind };
    const rings = kind === "timer" || kind === "alarm";

    it(`${kind}: Undo has it back whole, and it goes on meanwhile`, async () => {
      const saved = JSON.stringify(what());
      window.localStorage.setItem(key, saved);
      const { show, setRings } = await open({ ...base, away: [is] });
      const told = setRings.mock.lastCall;
      if (rings) expect(told).toEqual([7, expect.arrayContaining([expect.objectContaining({ alarm: kind === "alarm" })])]);
      // The minus: Undo may have it back, so the core has it as put away.
      show({ ...base, away: [is] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      if (rings) expect(setRings.mock.lastCall).toEqual(told);
      show({ ...base, away: [is], dock: [7] });
      expect(window.localStorage.getItem(key)).toBe(saved);
    });

    it(`${kind}: added again after Done and a restart it has what it had`, async () => {
      const saved = JSON.stringify(what());
      window.localStorage.setItem(key, saved);
      // One that was removed on the desktop meanwhile.
      window.localStorage.setItem("kd.timer.8", saved);
      const { show, setRings, unmount } = await open({ ...base, away: [is] });
      show({ ...base, takenOut: [gone] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      expect(window.localStorage.getItem("kd.timer.8")).toBeNull();
      if (rings) expect(setRings).toHaveBeenLastCalledWith(7, []);
      unmount();

      const again = await open({ ...base, takenOut: [gone] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      expect(again.setRings.mock.calls.filter(([, list]) => list.length > 0)).toEqual([]);
      again.show({ ...base, items: [{ ...is, x: 0, y: 0 }] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      if (rings) expect(again.setRings.mock.lastCall).toEqual([7, expect.arrayContaining([expect.objectContaining({ alarm: kind === "alarm" })])]);
      // Taken off the desktop itself, its own timer or alarm is gone as ever.
      again.show(base);
      expect(window.localStorage.getItem(key)).toBe(rings ? null : saved);
    });

    it(`${kind}: after "Unpin from dock" and added again it has what it had`, async () => {
      const saved = JSON.stringify(what());
      window.localStorage.setItem(key, saved);
      const { show, setRings } = await open({ ...base, dock: [7], away: [is] });
      const told = setRings.mock.lastCall;
      show({ ...base, takenOut: [gone] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      if (rings) expect(setRings).toHaveBeenLastCalledWith(7, []);
      show({ ...base, dock: [7], away: [is] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      if (rings) expect(setRings.mock.lastCall).toEqual(told);
    });

    it(`${kind}: the app ended with Edit dock open, and added again it has what it had`, async () => {
      const saved = JSON.stringify(what());
      window.localStorage.setItem(key, saved);
      const { show, unmount } = await open({ ...base, dock: [7], away: [is] });
      show({ ...base, away: [is] });
      // No Done: the page is never told that it is taken out.
      unmount();
      const again = await open({ ...base, takenOut: [gone] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      expect(again.setRings.mock.calls.filter(([, list]) => list.length > 0)).toEqual([]);
      again.show({ ...base, dock: [7], away: [is] });
      expect(window.localStorage.getItem(key)).toBe(saved);
      if (rings) expect(again.setRings.mock.lastCall).toEqual([7, expect.arrayContaining([expect.objectContaining({ alarm: kind === "alarm" })])]);
    });
  }

  it("says how long a timer that is out again has left, or that it is over, and rings no late sound", async () => {
    vi.useFakeTimers();
    try {
      const since = Date.now();
      window.localStorage.setItem("kd.timer.7", JSON.stringify([{ id: 1, name: "Pasta", length: 600_000, since, left: 600_000 }]));
      const { show, setRings } = await open({ ...base, takenOut: [{ id: 7, kind: "timer" }] });
      vi.setSystemTime(since + 240_000);
      show({ ...base, items: [{ id: 7, kind: "timer", size: "L", x: 0, y: 0 }] });
      expect(screen.getByRole("group", { name: /Timer/ }).textContent).toContain("6:00");
      show({ ...base, takenOut: [{ id: 7, kind: "timer" }] });
      vi.setSystemTime(since + 900_000);
      setRings.mockClear();
      show({ ...base, items: [{ id: 7, kind: "timer", size: "L", x: 0, y: 0 }] });
      expect(screen.getByRole("group", { name: /Timer/ }).textContent).toMatch(/0:00|Done|over/);
      // Its end has passed, and the core passes over one that has.
      for (const [, list] of setRings.mock.calls) for (const ring of list as { at: number }[]) expect(ring.at).toBeLessThan(Date.now());
    } finally {
      vi.useRealTimers();
    }
  });

  it("isn't the timer the Island shows, nor the alarm the Clock names, until it is out again", async () => {
    const now = Date.now();
    save(7, start(fresh(now), now));
    const list = [{ id: 1, at: 420, days: [0, 1, 2, 3, 4, 5, 6], name: "", on: true, once: null }];
    window.localStorage.setItem("kd.alarms.8", JSON.stringify({ list, stopped: 0, snoozed: null }));
    const heard: string[] = [];
    const hear = (event: Event) => heard.push((event as CustomEvent<string>).detail);
    window.addEventListener("kl-saved", hear);
    const { show } = await open({
      ...base,
      away: [
        { id: 7, kind: "focus", size: "M" },
        { id: 8, kind: "alarm", size: "M" },
      ],
    });
    const alarms = renderHook(() => useAll(alarmStore, undefined));
    expect(runningEntry(now)?.id).toBe(7);
    expect(alarms.result.current).toHaveLength(1);
    show({
      ...base,
      takenOut: [
        { id: 7, kind: "focus" },
        { id: 8, kind: "alarm" },
      ],
    });
    expect(runningEntry(now)).toBeNull();
    expect(focusWidgets()).toEqual([]);
    expect(alarms.result.current).toEqual([]);
    // Who shows them is told, here and in the other pages.
    expect(heard).toContain(TAKEN_OUT);
    expect(isFocusKey(TAKEN_OUT)).toBe(true);
    show({ ...base, dock: [7, 8], away: [{ id: 7, kind: "focus", size: "M" }, { id: 8, kind: "alarm", size: "M" }] });
    expect(runningEntry(now)?.id).toBe(7);
    expect(alarms.result.current).toHaveLength(1);
    window.removeEventListener("kl-saved", hear);
  });

  it("leaves one that is on the desktop too there, with what it has", async () => {
    window.localStorage.setItem("kd.sticky.7", '{"text":"Call Sam"}');
    const items = [{ id: 7, kind: "stickyNote" as const, size: "M" as const, x: 0, y: 0 }];
    const { show } = await open({ ...base, items, dock: [7] });
    show({ ...base, items, dock: [] });
    expect(screen.getByRole("group", { name: /Sticky/ })).toBeTruthy();
    expect(window.localStorage.getItem("kd.sticky.7")).toBe('{"text":"Call Sam"}');
  });
});

describe("A widget put away with another Scene", () => {
  it("isn't drawn, keeps what it had, and its alarm still rings", async () => {
    const list = [{ id: 1, at: 420, days: [0, 1, 2, 3, 4, 5, 6], name: "", on: true, once: null }];
    window.localStorage.setItem("kd.alarms.7", JSON.stringify({ list, stopped: 0, snoozed: null }));
    window.localStorage.setItem("kaleo.online.4", '{"site":"away"}');
    const fake = fakeCore({
      ...base,
      items: [],
      away: [
        { id: 7, kind: "alarm", size: "L" },
        { id: 4, kind: "githubChecks", size: "M" },
      ],
    });
    const setRings = vi.fn(() => Promise.resolve());
    render(<Desktop core={{ ...fake.core, local: { ...fake.core.local, setRings } }} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole("group")).toBeNull();
    expect(setRings).toHaveBeenLastCalledWith(7, expect.arrayContaining([expect.objectContaining({ alarm: true })]));
    expect(window.localStorage.getItem("kaleo.online.4")).toBe('{"site":"away"}');
    window.localStorage.clear();
  });

  it("makes way for the Scene's own, which arrive one after the other", async () => {
    const note = { id: 1, kind: "date", size: "M" } as const;
    const { publish } = await mounted();
    const all = () => screen.getAllByRole("group").filter((node) => node.classList.contains("kd-widget"));
    const arriving = () => all().map((node) => node.dataset.arriving !== undefined);
    expect(arriving()).toEqual([false]);

    // One the user adds is just there.
    const added = { id: 2, kind: "date", size: "S", x: 24, y: 24 } as const;
    act(() => {
      publish({ ...base, items: [...base.items, added] });
    });
    expect(arriving()).toEqual([false, false]);

    // Another Scene: both of its widgets arrive, the second a moment later.
    const scene: WidgetsView = {
      ...base,
      items: [
        { id: 3, kind: "date", size: "S", x: 24, y: 24 },
        { id: 4, kind: "date", size: "M", x: 600, y: 24 },
      ],
      away: [note, { id: 2, kind: "date", size: "S" }],
    };
    act(() => {
      publish(scene);
    });
    expect(arriving()).toEqual([true, true]);
    expect(all().map((node) => node.style.animationDelay)).toEqual([
      "calc(0 * var(--kd-dur-scene-widget-stagger))",
      "calc(1 * var(--kd-dur-scene-widget-stagger))",
    ]);

    // Dragged, and dropped: it doesn't arrive again.
    const [first] = all();
    if (!first) throw new Error("no widget");
    fireEvent.pointerDown(first, { button: 0, pointerId: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(first, { pointerId: 1, clientX: 40, clientY: 10 });
    fireEvent.pointerUp(first, { pointerId: 1, clientX: 40, clientY: 10 });
    expect(arriving()).toEqual([false, true]);

    // One added in the Scene is just there.
    act(() => {
      publish({ ...scene, items: [...scene.items, { id: 5, kind: "date", size: "S", x: 24, y: 220 }] });
    });
    expect(arriving()).toEqual([false, true, false]);
  });

  it("has one that was only in the dock come out alone", async () => {
    const { publish } = await mounted();
    const inDock: WidgetsView = { ...base, dock: [2], away: [{ id: 2, kind: "date", size: "M" }] };
    act(() => {
      publish(inDock);
    });
    const added = { id: 2, kind: "date", size: "M", x: 24, y: 24 } as const;
    act(() => {
      publish({ ...base, dock: [2], items: [...base.items, added] });
    });
    const all = screen.getAllByRole("group").filter((node) => node.classList.contains("kd-widget"));
    expect(all).toHaveLength(2);
    for (const node of all) expect(node.dataset.arriving).toBeUndefined();
  });

  it("has its page kept by the core for the same kinds as here", () => {
    const rust = readFileSync("crates/core/src/widgets.rs", "utf8");
    const list = /fn works_unseen[\s\S]*?matches!\(([\s\S]*?)\)/.exec(rust)?.[1] ?? "";
    const kept = [...list.matchAll(/Self::(\w+)/g)].map(([, kind = ""]) => kind.charAt(0).toLowerCase() + kind.slice(1));
    const working = (Object.keys(LOCAL) as LocalKind[]).filter(worksUnseen);
    expect(kept.sort()).toEqual(working.sort());
  });
});

describe("A widget waiting for room", () => {
  it("isn't drawn, and its alarm still rings until it is removed", async () => {
    const list = [{ id: 1, at: 420, days: [0, 1, 2, 3, 4, 5, 6], name: "", on: true, once: null }];
    window.localStorage.setItem("kd.alarms.7", JSON.stringify({ list, stopped: 0, snoozed: null }));
    const alarm: WidgetsView = { ...base, items: [], waiting: [{ id: 7, kind: "alarm", size: "L" }] };
    const fake = fakeCore(alarm);
    const setRings = vi.fn(() => Promise.resolve());
    render(<Desktop core={{ ...fake.core, local: { ...fake.core.local, setRings } }} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole("group")).toBeNull();
    expect(setRings).toHaveBeenLastCalledWith(7, expect.arrayContaining([expect.objectContaining({ alarm: true })]));

    // Back on the desktop, it is drawn and still rings.
    act(() => {
      fake.publish({ ...base, items: [{ id: 7, kind: "alarm", size: "L", x: 0, y: 0 }] });
    });
    expect(screen.getByRole("group", { name: "Alarm widget" })).toBeTruthy();
    expect(setRings).toHaveBeenLastCalledWith(7, expect.arrayContaining([expect.objectContaining({ alarm: true })]));

    act(() => {
      fake.publish({ ...base, items: [] });
    });
    expect(setRings).toHaveBeenLastCalledWith(7, []);
  });

  it("lets a timer that runs end with its sound", async () => {
    const since = Date.now();
    const timer = { id: 1, name: "Pasta", length: 600_000, since, left: 600_000 };
    window.localStorage.setItem("kd.timer.7", JSON.stringify([timer]));
    const fake = fakeCore({ ...base, items: [{ id: 7, kind: "timer", size: "L", x: 0, y: 0 }] });
    const setRings = vi.fn(() => Promise.resolve());
    render(<Desktop core={{ ...fake.core, local: { ...fake.core.local, setRings } }} />);
    await act(async () => {
      await Promise.resolve();
    });
    const ends = [{ at: since + 600_000, alarm: false }];
    expect(setRings).toHaveBeenLastCalledWith(7, ends);
    // The screen got smaller: it leaves the desktop, not its work.
    act(() => {
      fake.publish({ ...base, items: [], waiting: [{ id: 7, kind: "timer", size: "L" }] });
    });
    expect(screen.queryByRole("group")).toBeNull();
    expect(setRings).toHaveBeenLastCalledWith(7, ends);
  });

  it("hears that its alarm was stopped or snoozed in the toast", async () => {
    vi.useFakeTimers();
    try {
      const seven = new Date(2026, 11, 22, 7).getTime();
      vi.setSystemTime(seven - 1000);
      const list = [{ id: 1, at: 420, days: [0, 1, 2, 3, 4, 5, 6], name: "Early train", on: true, once: null }];
      window.localStorage.setItem("kd.alarms.7", JSON.stringify({ list, stopped: 0, snoozed: null }));
      const fake = fakeCore({ ...base, items: [], waiting: [{ id: 7, kind: "alarm", size: "L" }] });
      const setRings = vi.fn(() => Promise.resolve());
      let hear: (answer: AlarmAnswer) => void = () => undefined;
      const alarm: LocalCore["alarm"] = {
        stop: () => Promise.resolve(),
        snooze: () => Promise.resolve(),
        answer: () => Promise.resolve(null),
        onAnswer: (listener) => {
          hear = listener;
          return Promise.resolve(() => undefined);
        },
      };
      render(<Desktop core={{ ...fake.core, local: { ...fake.core.local, setRings, alarm } }} />);
      await act(() => vi.advanceTimersByTimeAsync(1100));
      expect(screen.queryByRole("group")).toBeNull();
      const kept = () => JSON.parse(window.localStorage.getItem("kd.alarms.7") ?? "{}") as { stopped: number; snoozed: unknown };

      hear({ widget: 7, at: seven + 5000, ring: seven, again: seven + 600_000 });
      await act(() => vi.advanceTimersByTimeAsync(1));
      expect(kept()).toMatchObject({ stopped: seven + 5000, snoozed: { id: 1, at: seven + 600_000 } });
      expect(setRings).toHaveBeenLastCalledWith(7, expect.arrayContaining([{ at: seven + 600_000, wall: null, id: 1, alarm: true, name: "Early train" }]));

      hear({ widget: 7, at: seven + 603_000, ring: seven + 600_000, again: null });
      await act(() => vi.advanceTimersByTimeAsync(1));
      expect(kept()).toMatchObject({ stopped: seven + 603_000, snoozed: null });
    } finally {
      vi.useRealTimers();
      window.localStorage.clear();
    }
  });

  it("reads nothing, on the PC or online, that only its face needs", async () => {
    const view: WidgetsView = {
      ...base,
      waiting: [
        { id: 8, kind: "cpu", size: "M" },
        { id: 9, kind: "githubStars", size: "M" },
      ],
    };
    const fake = fakeCore(view);
    const stars = vi.fn(quietOnlineCore.github.stars);
    const account = vi.fn(quietOnlineCore.github.account);
    const online = { ...quietOnlineCore, github: { ...quietOnlineCore.github, stars, account } };
    render(<Desktop core={{ ...fake.core, online }} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.getAllByRole("group")).toHaveLength(1);
    expect(fake.core.readCpu).not.toHaveBeenCalled();
    expect(account).not.toHaveBeenCalled();
    expect(stars).not.toHaveBeenCalled();
  });

  it("goes on for every local widget that keeps the core told of something", () => {
    const faces = import.meta.glob<string>("./local/*Widget.tsx", { query: "?raw", import: "default", eager: true });
    const telling = Object.values(faces).filter((code) => /\buse(Rings|Nudge|EveningKept)\(/.test(code));
    const kinds = Object.keys(LOCAL) as LocalKind[];
    expect(telling.length).toBeGreaterThan(0);
    expect(kinds.filter(worksUnseen)).toHaveLength(telling.length);
  });
});

describe("A desktop nobody can see", () => {
  // What WebView2 does when the core sets the controller's IsVisible.
  function seen(yes: boolean) {
    vi.spyOn(document, "visibilityState", "get").mockReturnValue(yes ? "visible" : "hidden");
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
  }

  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
    window.localStorage.clear();
  });

  it("stops its clocks and readings, and catches up at once when it is seen", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 5, 21, 27, 10));
    const { core } = await mounted({
      ...base,
      items: [
        { id: 1, kind: "analogClock", size: "M", x: 24, y: 24 },
        { id: 2, kind: "memory", size: "S", x: 384, y: 24 },
        { id: 3, kind: "cpu", size: "S", x: 564, y: 24 },
        { id: 4, kind: "battery", size: "M", x: 24, y: 204 },
      ],
    });
    const reads = () => core.readMemory.mock.calls.length + core.readCpu.mock.calls.length + core.readBattery.mock.calls.length;
    const clock = screen.getByRole("group", { name: "Analog clock widget" });
    const before = reads();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(reads()).toBeGreaterThan(before);
    expect(clock.textContent).toContain("21:27");

    seen(false);
    await act(() => vi.advanceTimersByTimeAsync(3_000));
    const covered = reads();
    const face = clock.innerHTML;
    await act(() => vi.advanceTimersByTimeAsync(60 * 60_000));
    expect(reads()).toBe(covered);
    expect(clock.innerHTML).toBe(face);

    // No timer runs in between: this is the first thing it does.
    seen(true);
    expect(reads()).toBe(covered + 3);
    expect(clock.textContent).toContain("22:27");
  });

  it("keeps the core told of an alarm however long it stays covered", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 5, 21, 27));
    const list = [{ id: 1, at: 420, days: [0, 1, 2, 3, 4, 5, 6], name: "", on: true, once: null }];
    window.localStorage.setItem("kd.alarms.7", JSON.stringify({ list, stopped: 0, snoozed: null }));
    const told: number[][] = [];
    const setRings = vi.fn((_widget: number, rings: readonly { at: number }[]) => {
      told.push(rings.map(({ at }) => at));
      return Promise.resolve();
    });
    const { core } = fakeCore({ ...base, items: [{ id: 7, kind: "alarm", size: "S", x: 24, y: 24 }] });
    render(<Desktop core={{ ...core, local: { ...core.local, setRings } }} />);
    await act(() => vi.advanceTimersByTimeAsync(100));
    seen(false);
    await act(() => vi.advanceTimersByTimeAsync(10 * 24 * 60 * 60_000));
    expect(told.at(-1)).toContain(new Date(2026, 11, 16, 7).getTime());
  });
});

/** Tab, as a browser does it: jsdom doesn't. False where the page kept it from going on. */
function tab(back = false) {
  const from = document.activeElement ?? document.body;
  return fireEvent.keyDown(from, { key: "Tab", shiftKey: back });
}

describe("the keyboard on the desktop (F6)", () => {
  const view: WidgetsView = {
    ...base,
    items: [
      { id: 1, kind: "stopwatch", size: "M", x: 0, y: 24 },
      { id: 2, kind: "date", size: "M", x: 600, y: 24 },
      { id: 3, kind: "recycleBin", size: "M", x: 0, y: 400 },
    ],
  };
  const widget = (name: string) => screen.getByRole("group", { name: `${name} widget` });
  const wait = () => act(() => new Promise((done) => setTimeout(done, 5)));

  it("goes to the widget the core names, with the ring at once, and on with F6", async () => {
    const fake = await mounted(view);
    fake.keysTo(1);
    const card = widget("Stopwatch");
    expect(document.activeElement).toBe(card);
    expect(card.dataset.keys).toBe("");
    fireEvent.keyDown(card, { key: "F6" });
    expect(fake.core.keysOn).toHaveBeenLastCalledWith({ widget: 1 }, false);
    fireEvent.keyDown(within(card).getAllByRole("button")[0] ?? card, { key: "F6", shiftKey: true });
    expect(fake.core.keysOn).toHaveBeenLastCalledWith({ widget: 1 }, true);
    // On to the next: the ring leaves the first.
    fake.keysTo(2);
    expect(document.activeElement).toBe(widget("Date"));
    expect(card.dataset).not.toHaveProperty("keys");
    expect(readFileSync("src/widgets/widgets.css", "utf8")).toMatch(/\.kd-widget\[data-keys\]:focus \{\s+outline: 2px solid var\(--kd-accent-mark\);\s+outline-offset: 1px;/);
  });

  it("keeps Tab inside the widget: it ends at the last control", async () => {
    const fake = await mounted(view);
    fake.keysTo(1);
    const buttons = within(widget("Stopwatch")).getAllByRole("button").filter((button) => !(button as HTMLButtonElement).disabled);
    expect(tab(true)).toBe(false);
    expect(tab()).toBe(true);
    buttons.at(-1)?.focus();
    expect(tab()).toBe(false);
    // Back from its first control: the widget, not the one before it.
    buttons[0]?.focus();
    expect(tab(true)).toBe(false);
    expect(document.activeElement).toBe(widget("Stopwatch"));
    // One with nothing to press: Tab has nowhere to go.
    fake.keysTo(2);
    expect(tab()).toBe(false);
  });

  it("opens the widget's menu with the menu key and Shift+F10", async () => {
    const fake = await mounted(view);
    fake.keysTo(2);
    fireEvent.keyDown(widget("Date"), { key: "ContextMenu" });
    fireEvent.keyDown(widget("Date"), { key: "F10", shiftKey: true });
    expect(fake.core.openMenu.mock.calls).toEqual([
      [2, true],
      [2, true],
    ]);
  });

  it("gives the keyboard back with Esc, from the widget and from a button in it", async () => {
    const fake = await mounted(view);
    fake.keysTo(1);
    fireEvent.keyDown(widget("Stopwatch"), { key: "Escape" });
    await wait();
    expect(fake.core.returnKeyboard).toHaveBeenCalledTimes(1);
    const button = within(widget("Stopwatch")).getAllByRole("button")[0];
    button?.focus();
    fireEvent.keyDown(button ?? document.body, { key: "Escape" });
    await wait();
    expect(fake.core.returnKeyboard).toHaveBeenCalledTimes(2);
  });

  it("leaves Esc to the widget first: it closes what is open and keeps the keyboard", async () => {
    const fake = fakeCore(view);
    fake.core.recycleBin.read.mockImplementation(() => Promise.resolve({ items: 3, bytes: 4096 } as never));
    render(<Desktop core={fake.core} />);
    await wait();
    fake.keysTo(3);
    const card = widget("Recycle Bin");
    const empty = within(card).getByRole("button", { name: /^Empty/ });
    empty.focus();
    fireEvent.click(empty);
    await wait();
    const asked = document.activeElement;
    expect(card.contains(asked)).toBe(true);
    fireEvent.keyDown(asked ?? card, { key: "Escape" });
    await wait();
    expect(fake.core.returnKeyboard).not.toHaveBeenCalled();
    expect(card.contains(document.activeElement)).toBe(true);
    fireEvent.keyDown(document.activeElement ?? card, { key: "Escape" });
    await wait();
    expect(fake.core.returnKeyboard).toHaveBeenCalledTimes(1);
  });

  it("gives the keyboard back when the last widget goes, and hears its keys with the focus on nothing", async () => {
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const fake = await mounted(view);
    fake.keysTo(2);
    act(() => {
      fake.publish({ ...view, items: [] });
    });
    await wait();
    expect(fake.core.returnKeyboard).toHaveBeenCalledTimes(1);
    // On its way to a widget that went.
    fake.keysTo(2);
    expect(fake.core.returnKeyboard).toHaveBeenCalledTimes(2);
    act(() => {
      fake.publish(view);
    });
    await wait();
    expect(document.activeElement).toBe(document.body);
    fireEvent.keyDown(document.body, { key: "F6" });
    expect(fake.core.keysOn).toHaveBeenLastCalledWith({ widget: 1 }, false);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(fake.core.returnKeyboard).toHaveBeenCalledTimes(3);
    fireEvent.keyDown(document.body, { key: "Tab" });
    expect(document.activeElement).toBe(widget("Stopwatch"));
    focused.mockRestore();
  });

  it("goes to what took the place when a widget is removed", async () => {
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const fake = await mounted(view);
    fake.keysTo(2);
    act(() => {
      fake.publish({ ...view, items: view.items.filter((item) => item.id !== 2) });
    });
    await wait();
    expect(document.activeElement).toBe(widget("Recycle Bin"));
    focused.mockRestore();
  });
});
