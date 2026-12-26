import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  AppIcon,
  PanelView,
  SearchApp,
  SearchCore,
  SearchResults,
  SearchWindowHit,
} from "../ipc/core";
import { runTogether } from "../test/narrator";
import { Search } from "./Search";

const panel: PanelView = {
  seq: 4,
  kind: "search",
  tile: null,
  keyboard: false,
  look: { dark: false, guard: 0, help: 0 },
  edge: "bottom",
  stage: "show",
};

const app = (
  name: string,
  id: string,
  extra: Partial<SearchApp> = {},
): SearchApp => ({
  id,
  name,
  icon: id.replace(/^dock:/, ""),
  windows: [],
  packaged: false,
  located: true,
  pinned: false,
  ...extra,
});

const word = app("Microsoft Word", "start:word");
const wordPad = app("WordPad", "start:wordpad");
const terminal = app("Terminal", "dock:aumid:terminal", {
  packaged: true,
  located: false,
  pinned: true,
  windows: [
    { id: "11", title: "PowerShell", minimized: false },
    { id: "12", title: "build", minimized: false },
  ],
});
const notes: SearchWindowHit["window"] = {
  id: "21",
  title: "Kaleo Dock - release notes",
  minimized: false,
};
const edge = app("Microsoft Edge", "dock:path:c:\\edge.exe", {
  windows: [notes],
});

/** What the fake core finds: a tiny search over a few apps. */
function found(query: string, all: boolean): SearchResults {
  const text = query.trim().toLowerCase();
  const apps = [word, wordPad, terminal, edge];
  const base = { query, calc: null, windows: [], ready: true, room: 900 };
  if (text === "") return { ...base, apps: all ? apps : [terminal, edge] };
  if (text === "12*(3+4)") {
    return {
      ...base,
      calc: { expression: "12 × (3 + 4)", result: "84", copy: "84" },
      apps: [],
    };
  }
  if (text === "release") {
    return {
      ...base,
      apps: [],
      windows: [{ window: notes, app: "Microsoft Edge", icon: edge.icon }],
    };
  }
  return {
    ...base,
    apps: apps.filter((one) => one.name.toLowerCase().includes(text)),
  };
}

function fakeCore(start: PanelView | null = panel) {
  let icons: ((icons: AppIcon[]) => void) | undefined;
  const core = {
    getPanel: vi.fn(() => Promise.resolve(start)),
    onPanel: vi.fn(() => Promise.resolve(() => undefined)),
    panelDrawn: vi.fn(() => Promise.resolve()),
    closePanel: vi.fn(() => Promise.resolve()),
    panelLeft: vi.fn(() => Promise.resolve()),
    getAppIcons: vi.fn(() =>
      Promise.resolve([
        { key: "aumid:terminal", url: "data:image/png;base64,AA" },
      ]),
    ),
    onAppIcons: vi.fn(() => Promise.resolve(() => undefined)),
    search: vi.fn((query: string, all: boolean) =>
      Promise.resolve(found(query, all)),
    ),
    onIndex: vi.fn(() => Promise.resolve(() => undefined)),
    loadIcons: vi.fn(() => Promise.resolve()),
    onSearchIcons: vi.fn((listener: (icons: AppIcon[]) => void) => {
      icons = listener;
      return Promise.resolve(() => undefined);
    }),
    choose: vi.fn(() => Promise.resolve()),
  } satisfies SearchCore;
  return {
    core,
    sendIcons: (added: AppIcon[]) => {
      icons?.(added);
    },
  };
}

async function settle() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function mounted(start: PanelView | null = panel) {
  const fake = fakeCore(start);
  render(<Search core={fake.core} />);
  await settle();
  return fake;
}

async function type(text: string) {
  fireEvent.change(screen.getByRole("combobox", { name: "Search" }), {
    target: { value: text },
  });
  await settle();
}

const options = () =>
  screen
    .getAllByRole("option")
    .map((option) => option.getAttribute("aria-label"));

describe("Start search", () => {
  beforeEach(() => {
    Object.defineProperty(document, "fonts", {
      configurable: true,
      value: { ready: Promise.resolve() },
    });
  });

  it("draws nothing for another panel, or before its first results", async () => {
    await mounted({ ...panel, kind: "control" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("is a combobox over a listbox of options, read by Narrator", async () => {
    await mounted();
    const field = screen.getByRole("combobox", { name: "Search" });
    const list = screen.getByRole("listbox");
    expect(screen.getByRole("dialog", { name: "Search" })).toBeTruthy();
    expect(field.getAttribute("aria-controls")).toBe(list.id);
    expect(field.getAttribute("aria-autocomplete")).toBe("list");
    expect(field.getAttribute("aria-expanded")).toBe("true");
    const first = screen.getAllByRole("option")[0];
    expect(field.getAttribute("aria-activedescendant")).toBe(first?.id);
    expect(first?.getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(field);
  });

  it("shows the dock's pinned apps before you type, and every app from All apps", async () => {
    const { core } = await mounted();
    expect(screen.getByText("Pinned")).toBeTruthy();
    expect(options()).toEqual([
      "Terminal, App, 2 windows",
      "Microsoft Edge, App, 1 window",
    ]);
    fireEvent.click(screen.getByRole("button", { name: "All apps" }));
    await settle();
    expect(core.search).toHaveBeenLastCalledWith("", true);
    expect(options()).toHaveLength(4);
  });

  it("filters as you type, best match first", async () => {
    const { core } = await mounted();
    await type("word");
    expect(core.search).toHaveBeenLastCalledWith("word", false);
    expect(options()).toEqual(["Microsoft Word, App", "WordPad, App"]);
    expect(screen.getByRole("group", { name: "Best match" })).toBeTruthy();
    expect(screen.getByRole("group", { name: "Apps" })).toBeTruthy();
  });

  it("moves the selection with the arrow keys and opens it with Enter", async () => {
    const { core } = await mounted();
    await type("word");
    const field = screen.getByRole("combobox", { name: "Search" });
    fireEvent.keyDown(field, { key: "ArrowDown" });
    const second = screen.getByRole("option", { name: "WordPad, App" });
    expect(field.getAttribute("aria-activedescendant")).toBe(second.id);
    expect(second.getAttribute("aria-selected")).toBe("true");
    fireEvent.keyDown(field, { key: "ArrowDown" });
    expect(field.getAttribute("aria-activedescendant")).toBe(second.id);
    fireEvent.keyDown(field, { key: "ArrowUp" });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "open",
      id: "start:word",
    });
  });

  it("offers the actions for the chosen app beside the results", async () => {
    const { core } = await mounted();
    await type("word");
    expect(screen.getByText("App, not running")).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: "Run as administrator" }),
    );
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "elevated",
      id: "start:word",
    });
    fireEvent.click(screen.getByRole("button", { name: "Open file location" }));
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "location",
      id: "start:word",
    });
  });

  it("lists a running app's windows, and Enter goes to the last one used", async () => {
    const { core } = await mounted();
    await type("term");
    expect(screen.getByText("2 windows open")).toBeTruthy();
    expect(
      screen.getAllByRole("button", { name: /, switch to this window$/ }),
    ).toHaveLength(2);
    expect(runTogether(document.body)).toEqual([]);
    expect(
      screen.getByText("Enter switches to the last window you used."),
    ).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Run as administrator" }),
    ).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /^build/ }));
    expect(core.choose).toHaveBeenLastCalledWith({ kind: "window", id: "12" });
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Enter" });
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "open",
      id: "dock:aumid:terminal",
    });
  });

  it("finds a window by its title and brings it forward", async () => {
    const { core } = await mounted();
    await type("release");
    expect(options()).toEqual([
      "Kaleo Dock - release notes, Microsoft Edge window",
    ]);
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Enter" });
    expect(core.choose).toHaveBeenLastCalledWith({ kind: "window", id: "21" });
  });

  it("works out a sum and copies its result with Enter", async () => {
    const { core } = await mounted();
    await type("12*(3+4)");
    expect(options()).toEqual(["84, Calculation"]);
    expect(screen.getByText("12 × (3 + 4)")).toBeTruthy();
    expect(screen.getByText("Enter copies the result.")).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Enter" });
    expect(core.choose).toHaveBeenLastCalledWith({ kind: "copy", text: "84" });
  });

  it("says when nothing is found", async () => {
    await mounted();
    await type("qwzx");
    expect(screen.getByText("No results for “qwzx”")).toBeTruthy();
    // Read out by a screen reader, with the keyboard still in the box.
    const said = screen.getByRole("status");
    expect(said.textContent).toContain("No results for “qwzx”");
    expect(said.textContent).toContain("Check the spelling");
    expect(document.activeElement).toBe(screen.getByRole("combobox"));
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.getByRole("combobox").getAttribute("aria-expanded")).toBe(
      "false",
    );
  });

  it("pins an app from its right-click menu, in the dock's words, and stays open", async () => {
    const { core } = await mounted();
    await type("word");
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.contextMenu(screen.getByRole("option", { name: "WordPad, App" }));
    // The row it is for is the chosen one.
    expect(
      screen.getByRole("option", { name: "WordPad, App" }).getAttribute("aria-selected"),
    ).toBe("true");
    const menu = screen.getByRole("menu", { name: "WordPad" });
    const pin = within(menu).getByRole("menuitem", { name: "Pin to dock" });
    expect(document.activeElement).toBe(pin);
    fireEvent.click(pin);
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "pin",
      id: "start:wordpad",
    });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(core.closePanel).not.toHaveBeenCalled();
    // Typing goes to the field again.
    expect(document.activeElement).toBe(screen.getByRole("combobox"));
  });

  it("offers Unpin from dock for an app that is pinned", async () => {
    const { core } = await mounted();
    fireEvent.contextMenu(
      screen.getByRole("option", { name: "Terminal, App, 2 windows" }),
    );
    fireEvent.click(screen.getByRole("menuitem", { name: "Unpin from dock" }));
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "unpin",
      id: "dock:aumid:terminal",
    });
  });

  it("opens the chosen app's menu with the menu key, and Esc closes the menu first", async () => {
    const { core } = await mounted();
    await type("word");
    const field = screen.getByRole("combobox", { name: "Search" });
    fireEvent.keyDown(field, { key: "ContextMenu" });
    expect(screen.getByRole("menu", { name: "Microsoft Word" })).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("menuitem"), { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(core.closePanel).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(field);
    // Shift+F10 is the same key for keyboards without one.
    fireEvent.keyDown(field, { key: "F10", shiftKey: true });
    expect(screen.getByRole("menuitem", { name: "Pin to dock" })).toBeTruthy();
    // A press elsewhere closes it and chooses nothing.
    fireEvent.pointerDown(field);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(core.choose).not.toHaveBeenCalled();
    fireEvent.keyDown(field, { key: "Escape" });
    expect(core.closePanel).toHaveBeenCalledWith(4);
  });

  it("a click elsewhere only closes the menu: it opens nothing (KD-287)", async () => {
    const { core } = await mounted();
    await type("word");
    fireEvent.contextMenu(screen.getByRole("option", { name: "WordPad, App" }));
    expect(screen.getByRole("menu")).toBeTruthy();
    // A whole click on another app's row, as a hand makes it: the press,
    // the release and the click that follows.
    const other = screen.getByRole("option", { name: "Microsoft Word, App" });
    fireEvent.pointerDown(other, { button: 0 });
    fireEvent.mouseDown(other, { button: 0 });
    fireEvent.pointerUp(other, { button: 0 });
    fireEvent.mouseUp(other, { button: 0 });
    fireEvent.click(other, { button: 0 });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(core.choose).not.toHaveBeenCalled();
    expect(core.closePanel).not.toHaveBeenCalled();
    // The next click is an ordinary one again.
    fireEvent.pointerDown(other, { button: 0 });
    fireEvent.click(other, { button: 0 });
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "open",
      id: "start:word",
    });
  });

  it("a press that closes the menu and never becomes a click leaves the next click alone", async () => {
    const { core } = await mounted();
    await type("word");
    fireEvent.contextMenu(screen.getByRole("option", { name: "WordPad, App" }));
    // Pressed on the field and let go somewhere else: no click follows.
    fireEvent.pointerDown(screen.getByRole("combobox"), { button: 0 });
    expect(screen.queryByRole("menu")).toBeNull();
    const row = screen.getByRole("option", { name: "WordPad, App" });
    fireEvent.pointerDown(row, { button: 0 });
    fireEvent.click(row, { button: 0 });
    expect(core.choose).toHaveBeenLastCalledWith({
      kind: "open",
      id: "start:wordpad",
    });
  });

  it("has no menu for a window, a sum or a command", async () => {
    await mounted();
    await type("release");
    fireEvent.contextMenu(screen.getByRole("option", { selected: true }));
    expect(screen.queryByRole("menu")).toBeNull();
    await type("12*(3+4)");
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "ContextMenu" });
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("closes with Esc", async () => {
    const { core } = await mounted();
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Escape" });
    expect(core.closePanel).toHaveBeenCalledWith(4);
  });

  it("asks only for the icons it has not got, and shows them as they come", async () => {
    const fake = await mounted();
    await type("word");
    expect(fake.core.loadIcons).toHaveBeenCalledWith([
      "start:word",
      "start:wordpad",
    ]);
    act(() => {
      fake.sendIcons([{ key: "start:word", url: "data:image/png;base64,BB" }]);
    });
    const row = screen.getByRole("option", { name: "Microsoft Word, App" });
    expect(row.querySelector("img")?.getAttribute("src")).toBe(
      "data:image/png;base64,BB",
    );
    await type("wor");
    expect(fake.core.loadIcons).toHaveBeenCalledTimes(1);
  });

  it("is never taller than the room above the dock", async () => {
    const fake = fakeCore();
    fake.core.search.mockImplementation((query: string, all: boolean) =>
      Promise.resolve({ ...found(query, all), room: 420 }),
    );
    render(<Search core={fake.core} />);
    await settle();
    expect(screen.getByRole("dialog").style.height).toBe("420px");
  });

  it("is never wider than the screen, with as many pinned apps in a row as fit (KD-116)", async () => {
    const pinned = Array.from({ length: 9 }, (_, at) => app(`App ${String(at)}`, `dock:${String(at)}`));
    const chosen = async (across: number | null) => {
      const fake = fakeCore({ ...panel, across });
      fake.core.search.mockImplementation((query: string, all: boolean) => Promise.resolve({ ...found(query, all), apps: pinned }));
      render(<Search core={fake.core} />);
      await settle();
      const width = screen.getByRole("dialog").style.width;
      const field = screen.getByRole("combobox");
      fireEvent.keyDown(field, { key: "ArrowDown" });
      const at = screen.getAllByRole("option").findIndex((option) => option.getAttribute("aria-selected") === "true");
      cleanup();
      return [width, at];
    };
    expect(await chosen(null)).toEqual(["680px", 6]);
    expect(await chosen(1904)).toEqual(["680px", 6]);
    // A portrait screen at 175%, and beside a dock on its side.
    expect(await chosen(601)).toEqual(["601px", 5]);
    expect(await chosen(505)).toEqual(["505px", 4]);
  });
});

it("draws an app's icon with a class the dock doesn't use", async () => {
  await mounted();
  const icon = document.querySelector("img");
  const dock = readFileSync("src/dock/Apps.css", "utf8");
  expect(icon?.className).toBe("search-app");
  expect(dock).not.toMatch(/\.search-app\b/);
});

describe("Kaleo's commands in search", () => {
  function commands() {
    return {
      oneShot: vi.fn(() => Promise.resolve(true)),
      emptyBin: vi.fn(),
      mic: {
        read: () => Promise.resolve({ muted: false }),
        mute: vi.fn(),
      },
    };
  }
  async function opened(query: string) {
    const { core } = fakeCore();
    const does = commands();
    render(<Search core={{ ...core, commands: does }} />);
    await settle();
    await type(query);
    await settle();
    return { core, does };
  }
  const enter = async () => {
    fireEvent.keyDown(screen.getByRole("combobox", { name: "Search" }), {
      key: "Enter",
    });
    await settle();
  };

  it("runs the one that is chosen, then closes", async () => {
    const { core, does } = await opened("lock");
    expect(options()).toEqual(["Lock PC, Command"]);
    await enter();
    expect(does.oneShot).toHaveBeenCalledWith("lock");
    expect(core.closePanel).toHaveBeenCalledWith(4);
    expect(core.choose).not.toHaveBeenCalled();
  });

  it("asks before it empties the bin, and stays open to ask", async () => {
    const { core, does } = await opened("empty bin");
    await enter();
    expect(does.emptyBin).not.toHaveBeenCalled();
    expect(core.closePanel).not.toHaveBeenCalled();
    expect(options()).toEqual(["Empty bin, Enter again to do it"]);
    await enter();
    expect(does.emptyBin).toHaveBeenCalledTimes(1);
    expect(core.closePanel).toHaveBeenCalledTimes(1);
  });

  it("says so and stays when Windows refuses", async () => {
    const { core, does } = await opened("sleep");
    does.oneShot.mockResolvedValueOnce(false);
    await enter();
    expect(options()).toEqual(["Sleep, Couldn’t"]);
    expect(core.closePanel).not.toHaveBeenCalled();
  });

  it("only finds them: nothing runs from what is typed", async () => {
    const { does } = await opened("shutdown /s");
    expect(screen.queryAllByRole("option")).toEqual([]);
    await enter();
    expect(does.oneShot).not.toHaveBeenCalled();
  });

  it("mutes the microphone", async () => {
    const { does } = await opened("mute mic");
    await enter();
    expect(does.mic.mute).toHaveBeenCalledWith(true);
  });
});
