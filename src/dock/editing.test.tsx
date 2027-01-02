import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DockEditCore, EditOver } from "../edit/core";
import type { CalendarView, WidgetKind, WidgetsView } from "../ipc/bindings";
import type { DockAppInfo, DockCore, DockPlacement, DockWidgetsCore, PanelView } from "../ipc/core";
import { sampleDock } from "../library/sample";
import { Dock } from "./Dock";

const calendar: CalendarView = { locale: "en-GB", firstDay: 1, firstWeek: 2, hour12: false };
const noStop = () => undefined;
const quiet = () => Promise.resolve();
const never = () => Promise.resolve(noStop);

const placement = (edge: DockPlacement["edge"]): DockPlacement => ({
  edge,
  size: "m",
  reserve: true,
  glassPx: 62,
  gapPx: 8,
  grownPx: 0,
  movePx: 0,
  windowWidthPx: 0,
  windowHeightPx: 0,
  hidden: false,
  changing: false,
});

const app = (key: string, name: string, pinned = true): DockAppInfo => ({
  key,
  name,
  pinned,
  active: false,
  attention: false,
  starting: false,
  cameBack: false,
  windows: [],
});
const APPS = [app("a", "Files"), app("b", "Mail"), app("c", "Recorder", false)];

const layout = (kinds: WidgetKind[]): WidgetsView => ({
  items: kinds.map((kind, at) => ({ id: at + 1, kind, size: "M", x: 0, y: 0 })),
  calendar,
  dock: kinds.map((_, at) => at + 1),
  held: [],
  waiting: [],
  away: [], takenOut: [],
  forget: true,
});

const open: PanelView = {
  seq: 3,
  kind: "edit",
  tile: null,
  keyboard: false,
  look: { dark: true, guard: 55 },
  edge: "bottom",
  stage: "show",
};

/** Slots of 44 px from 0, and widget tiles of 100 from 400 with 8 between, along either dock of 1000. */
function lay() {
  const box = (start: number, size: number, side: boolean) =>
    side ? new DOMRect(0, start, 60, size) : new DOMRect(start, 0, size, 60);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function measure(this: Element) {
    const side = this.closest('[data-edge="left"]') !== null;
    if (this.matches("nav, .dock-band")) return box(0, 1000, side);
    if (this.matches(".apps > li")) return box([...(this.parentElement?.children ?? [])].indexOf(this) * 44, 44, side);
    if (this.matches(".dock-widgets > .dock-w")) {
      const all = [...(this.parentElement?.children ?? [])].filter((one) => !one.matches(".dock-more"));
      return box(400 + all.indexOf(this) * 108, 100, side);
    }
    return box(0, 0, side);
  });
  for (const name of ["clientWidth", "clientHeight"] as const) {
    vi.spyOn(Element.prototype, name, "get").mockReturnValue(1000);
  }
  const place = (name: "offsetLeft" | "offsetTop" | "offsetWidth" | "offsetHeight", read: (slot: HTMLElement) => number) =>
    vi.spyOn(HTMLElement.prototype, name, "get").mockImplementation(function measure(this: HTMLElement) {
      return this.matches(".apps > li") ? read(this) : 0;
    });
  const at = (slot: HTMLElement) => [...(slot.parentElement?.children ?? [])].indexOf(slot) * 44;
  place("offsetLeft", at);
  place("offsetTop", at);
  place("offsetWidth", () => 44);
  place("offsetHeight", () => 44);
}

interface Options {
  edge?: DockPlacement["edge"];
  kinds?: WidgetKind[];
  start?: PanelView | null;
}

function setUp({ edge = "bottom", kinds = ["cpu", "memory"], start = open }: Options = {}) {
  let panels: (panel: PanelView | null) => void = noStop;
  const drags = new Set<(over: EditOver | null) => void>();
  let apps: (apps: DockAppInfo[]) => void = noStop;
  let widgets: (view: WidgetsView) => void = noStop;
  const escapes = new Set<() => void>();
  const dock = {
    getPlacement: () => Promise.resolve(placement(edge)),
    onPlacement: never,
    ready: () => Promise.resolve(true),
    settled: quiet,
    slid: quiet,
    openMenu: vi.fn(quiet),
    setActive: quiet,
    setRaised: vi.fn(quiet),
    reportHoverFrame: quiet,
    reportMotion: quiet,
    reportTray: quiet,
    reportTexts: ({ nth }) => Promise.resolve({ nth, patches: [] }),
    onPatches: () => Promise.resolve(() => undefined),
    onPulse: never,
    onFocusApps: never,
    onKeysToDock: never,
    getApps: () => Promise.resolve(APPS),
    onApps: (next: typeof apps) => {
      apps = next;
      return Promise.resolve(noStop);
    },
    getAppIcons: () => Promise.resolve([]),
    onAppIcons: never,
    dockPressed: quiet,
    returnKeyboard: vi.fn(quiet),
    keysOn: vi.fn(quiet),
    clickApp: vi.fn(quiet),
    openAppMenu: vi.fn(quiet),
    openMoreApps: vi.fn(quiet),
    reportBehind: quiet,
    openStart: vi.fn(quiet),
    showDesktop: vi.fn(quiet),
    openSearch: vi.fn(quiet),
    showPreview: vi.fn(quiet),
    hidePreview: quiet,
    showTooltip: vi.fn(quiet),
    hideTooltip: quiet,
    getDragThreshold: () => Promise.resolve(4),
    dragStarted: quiet,
    dragApp: vi.fn(quiet),
    dragOutside: quiet,
    onDragEscape: never,
  } satisfies DockCore;
  const edit = {
    getPanel: () => Promise.resolve(start),
    onPanel: (next: typeof panels) => {
      panels = next;
      return Promise.resolve(noStop);
    },
    dragStarted: vi.fn(quiet),
    onDragEscape: (next: () => void) => {
      escapes.add(next);
      return Promise.resolve(() => escapes.delete(next));
    },
    getDragThreshold: () => Promise.resolve(4),
    put: vi.fn<DockEditCore["put"]>(),
    takeOut: vi.fn<DockEditCore["takeOut"]>(),
    moveWidget: vi.fn<DockEditCore["moveWidget"]>(),
    undo: vi.fn(),
    keysToPanel: vi.fn(),
    close: vi.fn(),
    onDragged: (next: (over: EditOver | null) => void) => {
      drags.add(next);
      return Promise.resolve(() => drags.delete(next));
    },
  } satisfies DockEditCore;
  const tiles: DockWidgetsCore = {
    ...sampleDock("cpu", calendar),
    getWidgets: () => Promise.resolve(layout(kinds)),
    onWidgets: (next) => {
      widgets = next;
      return Promise.resolve(noStop);
    },
    openMenu: vi.fn(quiet),
  };
  return {
    dock,
    edit,
    tiles,
    show: (panel: PanelView | null) => {
      act(() => {
        panels(panel);
      });
    },
    over: (over: Partial<EditOver> | null) => {
      act(() => {
        const whole = { tile: { type: "app", id: "start:x" }, name: null, icon: null, key: null, x: 0, y: 0, dropped: false } as const;
        for (const tell of drags) tell(over && { ...whole, ...over });
      });
    },
    apps: (next: DockAppInfo[]) => {
      act(() => {
        apps(next);
      });
    },
    widgets: (next: WidgetsView) => {
      act(() => {
        widgets(next);
      });
    },
    escape: () => {
      act(() => {
        for (const tell of escapes) tell();
      });
    },
  };
}

async function draw(set: ReturnType<typeof setUp>) {
  const { container } = render(<Dock core={set.dock} widgets={set.tiles} edit={set.edit} />);
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
  return container;
}

const minuses = () => screen.queryAllByRole("button", { name: /^Take .* out of the dock$/ });
const slots = (container: HTMLElement) => [...container.querySelectorAll<HTMLElement>(".apps > li")].map((li) => li.dataset.slot);
const ids = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLElement>(".dock-widgets > .dock-w:not(.dock-more)")].map((one) => one.dataset.widgetId ?? "incoming");

describe("The dock while it is edited (KD-417)", () => {
  beforeEach(() => {
    lay();
    Element.prototype.setPointerCapture = vi.fn();
    Element.prototype.hasPointerCapture = vi.fn(() => false);
  });
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("has a minus on each pinned app and each widget for as long as the panel is open, and on nothing else", async () => {
    const set = setUp({ start: null });
    await draw(set);
    expect(minuses()).toHaveLength(0);
    set.show(open);
    expect(minuses().map((one) => one.getAttribute("aria-label"))).toEqual([
      "Take Files out of the dock",
      "Take Mail out of the dock",
      "Take CPU out of the dock",
      "Take Memory out of the dock",
    ]);
    set.show({ ...open, stage: "leave" });
    expect(minuses()).toHaveLength(0);
  });

  it("takes out what its minus is on, says so, and the keyboard goes to the next one", async () => {
    const set = setUp();
    await draw(set);
    const [files, mail, cpu] = minuses();
    if (!files || !mail || !cpu) throw new Error("no minus");
    files.focus();
    fireEvent.click(files, { detail: 0 });
    expect(set.edit.takeOut).toHaveBeenLastCalledWith({ type: "app", key: "a" });
    expect(document.activeElement).toBe(mail);
    expect(screen.getByText("Files, taken out of the dock")).toBeTruthy();
    fireEvent.click(cpu, { detail: 1 });
    expect(set.edit.takeOut).toHaveBeenLastCalledWith({ type: "widget", id: 1 });
    expect(document.activeElement).toBe(mail);
  });

  it("opens nothing: no app, no menu, no preview, no panel", async () => {
    vi.useFakeTimers();
    const set = setUp();
    const container = await draw(set);
    const files = screen.getByRole("button", { name: /^Files/ });
    const cpu = container.querySelector('[data-widget-id="1"]');
    if (!cpu) throw new Error("no widget");
    for (const one of [files, cpu]) {
      fireEvent.pointerEnter(one);
      fireEvent.pointerMove(one, { clientX: 100, clientY: 20 });
      fireEvent.click(one);
      fireEvent(one, new MouseEvent("auxclick", { bubbles: true, button: 1 }));
      fireEvent.contextMenu(one);
      fireEvent.keyDown(one, { key: "ContextMenu" });
    }
    fireEvent.contextMenu(screen.getByRole("navigation"));
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    const { dock } = set;
    for (const opens of [dock.clickApp, dock.openMenu, dock.openAppMenu, dock.showPreview, dock.showTooltip, set.tiles.openMenu]) {
      expect(opens).not.toHaveBeenCalled();
    }
    for (const own of [".app-start", ".app-search", ".show-desktop"]) {
      expect(container.querySelector(own)?.closest("[inert]"), own).not.toBeNull();
    }
    vi.useRealTimers();
  });

  it("closes with Esc, takes back with Ctrl+Z, and gives the keyboard to the panel at either end and with F6", async () => {
    const set = setUp();
    await draw(set);
    const files = screen.getByRole("button", { name: /^Files/ });
    files.focus();
    fireEvent.keyDown(files, { key: "z", ctrlKey: true });
    expect(set.edit.undo).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(files, { key: "F6" });
    fireEvent.keyDown(files, { key: "Tab", shiftKey: true });
    fireEvent.keyDown(files, { key: "Tab" });
    const last = minuses().at(-1);
    if (last) fireEvent.keyDown(last, { key: "Tab" });
    expect(set.edit.keysToPanel).toHaveBeenCalledTimes(3);
    fireEvent.keyDown(files, { key: "Escape" });
    expect(set.edit.close).toHaveBeenCalledTimes(1);
    expect(set.dock.returnKeyboard).not.toHaveBeenCalled();
    expect(set.dock.keysOn).not.toHaveBeenCalled();
  });

  it("moves a widget with the pointer, and puts it back on Esc or off the dock", async () => {
    const set = setUp();
    const container = await draw(set);
    const group = container.querySelector<HTMLElement>(".dock-widgets");
    const cpu = () => container.querySelector<HTMLElement>('[data-widget-id="1"]');
    const at = (x: number, y = 30) => ({ pointerId: 1, button: 0, buttons: 1, clientX: x, clientY: y });
    const pull = (x: number, y = 30) => {
      const tile = cpu();
      if (!tile || !group) throw new Error("no widget");
      fireEvent.pointerDown(tile, at(450));
      fireEvent.pointerMove(group, at(460));
      fireEvent.pointerMove(group, at(x, y));
      return group;
    };
    // 400 to 500 and 508 to 608: past the middle of the second.
    pull(520);
    expect(set.edit.dragStarted).toHaveBeenCalledTimes(1);
    expect(cpu()?.style.transform).toBe("translateX(70px)");
    expect(container.querySelector<HTMLElement>('[data-widget-id="2"]')?.style.transform).toBe("translateX(-108px)");
    set.escape();
    expect(set.edit.moveWidget).toHaveBeenLastCalledWith(1, null);
    expect(cpu()?.style.transform).toBe("");
    expect(ids(container)).toEqual(["1", "2"]);

    fireEvent.pointerUp(pull(520, -200), at(520, -200));
    expect(set.edit.moveWidget).toHaveBeenLastCalledWith(1, null);
    fireEvent.pointerUp(pull(520), at(520));
    expect(set.edit.moveWidget).toHaveBeenLastCalledWith(1, 1);
    expect(ids(container)).toEqual(["2", "1"]);
  });

  // It reaches 24 px in from the corner, to the middle of an app's icon: a
  // press there is as often the start of a drag as it is meant for it.
  it("moves what a minus is on, when the press on the minus moves", async () => {
    const set = setUp();
    const container = await draw(set);
    const [files, , cpu] = minuses();
    const tiles = container.querySelector<HTMLElement>(".dock-widgets");
    const list = container.querySelector<HTMLElement>(".apps");
    if (!files || !cpu || !tiles || !list) throw new Error("no minus");
    const at = (x: number, buttons = 1) => ({ pointerId: 1, button: 0, buttons, clientX: x, clientY: 30 });

    // Start and Search first, then slots of 44 from 88: past the middle of the second.
    fireEvent.pointerDown(files, at(110));
    fireEvent.pointerMove(list, at(118));
    fireEvent.pointerMove(list, at(160));
    fireEvent.pointerUp(list, at(160, 0));
    expect(set.dock.dragApp).toHaveBeenCalledTimes(1);
    expect(set.dock.dragApp).toHaveBeenLastCalledWith("a", { kind: "dropped", to: 1 });
    expect(slots(container).slice(2, 5)).toEqual(["b", "a", "c"]);
    fireEvent.click(files, { detail: 1 });

    fireEvent.pointerDown(cpu, at(490));
    fireEvent.pointerMove(tiles, at(500));
    fireEvent.pointerMove(tiles, at(560));
    fireEvent.pointerUp(tiles, at(560, 0));
    expect(set.edit.moveWidget).toHaveBeenLastCalledWith(1, 1);
    expect(ids(container)).toEqual(["2", "1"]);
    fireEvent.click(cpu, { detail: 1 });
    expect(set.edit.takeOut).not.toHaveBeenCalled();
  });

  // After a captured drag the mouse sends no click: the next one can be Enter's (KD-624).
  it("takes out with the first Enter on a minus after a drag", async () => {
    const set = setUp();
    const container = await draw(set);
    const tiles = container.querySelector<HTMLElement>(".dock-widgets");
    const list = container.querySelector<HTMLElement>(".apps");
    const [files, , cpu] = minuses();
    if (!files || !cpu || !tiles || !list) throw new Error("no minus");
    const at = (x: number, buttons = 1) => ({ pointerId: 1, button: 0, buttons, clientX: x, clientY: 30 });
    for (const [group, minus, x, to] of [[list, files, 110, 160], [tiles, cpu, 490, 560]] as const) {
      fireEvent.pointerDown(minus, at(x));
      fireEvent.pointerMove(group, at(to));
      fireEvent.pointerUp(group, at(to, 0));
      fireEvent.click(minus, { detail: 0 });
    }
    expect(set.edit.takeOut.mock.calls).toEqual([[{ type: "app", key: "a" }], [{ type: "widget", id: 1 }]]);
  });

  it("takes out what a minus is on, when the press on it stands still or wobbles", async () => {
    const set = setUp();
    await draw(set);
    const [files, , cpu] = minuses();
    if (!files || !cpu) throw new Error("no minus");
    const at = (x: number, buttons = 1) => ({ pointerId: 1, button: 0, buttons, clientX: x, clientY: 30 });
    for (const [minus, x] of [[files, 110], [cpu, 490]] as const) {
      fireEvent.pointerDown(minus, at(x));
      fireEvent.pointerMove(minus, at(x + 3));
      fireEvent.pointerUp(minus, at(x + 3, 0));
      fireEvent.click(minus, { detail: 1 });
    }
    expect(set.edit.takeOut.mock.calls).toEqual([[{ type: "app", key: "a" }], [{ type: "widget", id: 1 }]]);
    expect(set.edit.moveWidget).not.toHaveBeenCalled();
    expect(set.dock.dragApp).not.toHaveBeenCalled();
  });

  it("moves the focused widget with Alt+Shift+arrow, along a side dock too, and says where", async () => {
    for (const [edge, ahead, back] of [["bottom", "ArrowRight", "ArrowLeft"], ["left", "ArrowDown", "ArrowUp"]] as const) {
      const set = setUp({ edge });
      const container = await draw(set);
      const cpu = container.querySelector<HTMLElement>('[data-widget-id="1"]');
      cpu?.focus();
      if (cpu) fireEvent.keyDown(cpu, { key: ahead, altKey: true, shiftKey: true });
      expect(set.edit.moveWidget, edge).toHaveBeenLastCalledWith(1, 1);
      expect(ids(container)).toEqual(["2", "1"]);
      expect(document.activeElement).toBe(container.querySelector('[data-widget-id="1"]'));
      expect(within(container).getByText("CPU, moved to position 2 of 2")).toBeTruthy();
      if (cpu) fireEvent.keyDown(cpu, { key: back, altKey: true, shiftKey: true });
      expect(set.edit.moveWidget).toHaveBeenLastCalledWith(1, 0);
      container.remove();
    }
  });

  it("makes room for an app that is dragged in, and puts it where it is let go", async () => {
    const set = setUp();
    const container = await draw(set);
    // Start, Search, then the apps from 88 px, 44 each.
    set.over({ name: "Photos", icon: "data:photos", x: 140 });
    expect(slots(container)).toEqual(["start", "search", "a", "incoming", "b", "c"]);
    expect(container.querySelector('[data-slot="incoming"] img')?.getAttribute("src")).toBe("data:photos");
    set.over({ x: 900 });
    expect(slots(container)).toEqual(["start", "search", "a", "b", "c", "incoming"]);
    set.over(null);
    expect(slots(container)).toEqual(["start", "search", "a", "b", "c"]);
    expect(set.edit.put).not.toHaveBeenCalled();

    set.over({ name: "Photos", x: 140 });
    set.over({ x: 140, dropped: true });
    expect(set.edit.put).toHaveBeenCalledWith({ type: "app", id: "start:x" }, 1);
    // It keeps its place until the core has it, and is there at once then.
    expect(slots(container)).toEqual(["start", "search", "a", "incoming", "b", "c"]);
    const [files, ...rest] = APPS;
    if (files) set.apps([files, app("x", "Photos"), ...rest]);
    expect(slots(container)).toEqual(["start", "search", "a", "x", "b", "c"]);
    expect(container.querySelector("[data-entering]")).toBeNull();
  });

  it("moves an app that stands there already instead of having it twice", async () => {
    const set = setUp();
    const container = await draw(set);
    set.over({ name: "Files", key: "a", x: 900 });
    expect(slots(container)).toEqual(["start", "search", "b", "c", "incoming"]);
  });

  it("makes room for a widget among the widgets, also as the first one", async () => {
    const set = setUp();
    const container = await draw(set);
    const weather = { type: "widget", kind: "weather" } as const;
    set.over({ tile: weather, x: 504 });
    expect(ids(container)).toEqual(["1", "incoming", "2"]);
    expect(slots(container)).not.toContain("incoming");
    set.over({ tile: weather, x: 504, dropped: true });
    expect(set.edit.put).toHaveBeenCalledWith(weather, 1);
    set.widgets({ ...layout(["cpu", "memory", "weather"]), dock: [1, 3, 2] });
    expect(ids(container)).toEqual(["1", "3", "2"]);

    const none = setUp({ kinds: [] });
    const empty = await draw(none);
    none.over({ tile: weather, x: 504 });
    expect(ids(empty)).toEqual(["incoming"]);
    none.over({ tile: weather, x: 504, dropped: true });
    expect(none.edit.put).toHaveBeenCalledWith(weather, 0);
  });

  it("gives up the place of a tile that never came in", async () => {
    vi.useFakeTimers();
    const set = setUp();
    const container = await draw(set);
    set.over({ name: "Photos", x: 140 });
    set.over({ x: 140, dropped: true });
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(slots(container)).toEqual(["start", "search", "a", "b", "c"]);
    vi.useRealTimers();
  });
});

describe("The minus", () => {
  const css = readFileSync("src/dock/editing.css", "utf8");
  it("is 24 px to hit at 16 and at 18", () => {
    expect(css).toContain("inset: 0 0 calc(var(--minus) - 24px) calc(var(--minus) - 24px)");
  });
  // KD-623: it reached over the icon's middle, and a still press there took the app out.
  it("lies on an app's icon no further than it is drawn", () => {
    const rule = /\.apps > li > \.dock-minus::after \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toContain("inset: calc(-1 * var(--out)) calc(-1 * var(--out)) 0 0;");
    expect(rule).toContain("border-bottom-left-radius: calc(var(--minus) / 2);");
  });
});
