import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MenuCore, MenuView } from "../ipc/core";
import { Menu } from "./Menu";
import { readFileSync } from "node:fs";

/** The app menu as Figma draws it: Recent, then the app, then Close. */
const appMenu: MenuView = {
  seq: 7,
  // jsdom's window.
  width: 1024,
  height: 768,
  keyboard: false,
  look: { dark: false, guard: 0 },
  apps: [],
  widgets: [],
  sections: [
    {
      heading: "Recent",
      items: [
        { id: 100, label: "notes.txt", icon: "document", hint: null },
        { id: 101, label: "todo.txt", icon: "document", hint: null },
      ],
      scrolls: true,
    },
    {
      heading: null,
      items: [
        { id: 1, label: "New window", icon: "desktop", hint: null },
        { id: 3, label: "Unpin from dock", icon: "pin", hint: null },
      ],
      scrolls: false,
    },
    {
      heading: null,
      items: [{ id: 4, label: "Close window", icon: "dismiss", hint: "Alt+F4" }],
      scrolls: false,
    },
  ],
};

/** Figma "Jump list - Chrome": Pinned and Recent, Tasks, the app, End task and Close. */
const jumpList: MenuView = {
  ...appMenu,
  seq: 8,
  sections: [
    { heading: "Pinned", items: [{ id: 100, label: "kaleodock.com", icon: "web", hint: null }], scrolls: true },
    { heading: "Recent", items: [{ id: 101, label: "Projects", icon: "folder", hint: null }], scrolls: true },
    {
      heading: "Tasks",
      items: [{ id: 102, label: "New incognito window", icon: "private", hint: null }],
      scrolls: false,
    },
    { heading: null, items: [{ id: 1, label: "New window", icon: "desktop", hint: null }], scrolls: false },
    {
      heading: null,
      items: [
        { id: 8, label: "End task", icon: "endTask", hint: null },
        { id: 4, label: "Close all 3 windows", icon: "dismiss", hint: null },
      ],
      scrolls: false,
    },
  ],
};

function fakeCore() {
  let listener: ((next: MenuView | null) => void) | undefined;
  const core = {
    getMenu: vi.fn(() => Promise.resolve<MenuView | null>(null)),
    onMenu: vi.fn((next: (menu: MenuView | null) => void) => {
      listener = next;
      return Promise.resolve(() => {
        listener = undefined;
      });
    }),
    menuDrawn: vi.fn<(seq: number) => Promise<void>>(() => Promise.resolve()),
    choose: vi.fn<(seq: number, id: number | null) => Promise<void>>(() => Promise.resolve()),
  } satisfies MenuCore;
  return { core, emit: (next: MenuView | null) => listener?.(next) };
}

async function mounted(shown: MenuView = appMenu) {
  const fake = fakeCore();
  const view = render(<Menu core={fake.core} />);
  await act(async () => {
    await Promise.resolve();
  });
  act(() => {
    fake.emit(shown);
  });
  return { ...fake, ...view };
}

function rows() {
  return screen.getAllByRole("menuitem");
}

describe("Menu", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("draws the parts with the heading, dividers between them, and the hint", async () => {
    const { container } = await mounted();
    expect(screen.getByRole("menu")).toBeTruthy();
    expect(screen.getAllByRole("group")).toHaveLength(3);
    expect(container.querySelectorAll(".menu-divider")).toHaveLength(2);
    expect(container.querySelector(".menu-heading")?.textContent).toBe("Recent");
    expect(rows().map((row) => row.textContent)).toEqual([
      "notes.txt",
      "todo.txt",
      "New window",
      "Unpin from dock",
      "Close windowAlt+F4",
    ]);
    expect(container.querySelector(".menu-row .menu-icon")?.getAttribute("data-icon")).toBe("file");
    // Named by the label alone; the hint is its shortcut.
    const close = screen.getByRole("menuitem", { name: "Close window" });
    expect(close.getAttribute("aria-keyshortcuts")).toBe("Alt+F4");
  });

  it("puts the file groups in one scrolling area with no divider between them", async () => {
    const { container, core } = await mounted(jumpList);
    const scroll = container.querySelectorAll(".menu-scroll");
    expect(scroll).toHaveLength(1);
    expect([...(scroll[0]?.querySelectorAll(".menu-heading") ?? [])].map((h) => h.textContent)).toEqual([
      "Pinned",
      "Recent",
    ]);
    expect(scroll[0]?.querySelector(".menu-divider")).toBeNull();
    // Dividers before Tasks, the app's part and End task with Close.
    expect(container.querySelectorAll(".menu-divider")).toHaveLength(3);
    expect(screen.getByRole("group", { name: "Tasks" })).toBeTruthy();
    const icons = [...container.querySelectorAll(".menu-row .menu-icon")].map((icon) => icon.getAttribute("data-icon"));
    expect(icons).toEqual(["globe", "folder-open", "eye-off", "monitor", "close-circle", "close"]);
    fireEvent.click(screen.getByRole("menuitem", { name: "End task" }));
    expect(core.choose).toHaveBeenCalledWith(8, 8);
  });

  it("scrolls a menu taller than the work area, every row in reach", async () => {
    const items = Array.from({ length: 100 }, (_, at) => ({
      id: at + 1,
      label: `Row ${String(at + 1)}`,
      icon: "none" as const,
      hint: null,
    }));
    const { container, core } = await mounted({ ...appMenu, seq: 9, sections: [{ heading: null, items, scrolls: false }] });
    // Every row is in the list that scrolls; the card around it is the window.
    const list = container.querySelector(".menu > .menu-list");
    expect(list?.querySelectorAll("[role=menuitem]")).toHaveLength(100);
    expect(rows()).toHaveLength(100);
    const css = readFileSync("src/menu/Menu.css", "utf8");
    expect(/\n\.menu-list \{([^}]*)\}/.exec(css)?.[1]).toMatch(/min-height: 0;\s+overflow-y: auto;/);
    // Reached from the keyboard: focus scrolls a row into sight.
    fireEvent.keyDown(screen.getByRole("menu"), { key: "End" });
    expect(document.activeElement?.textContent).toBe("Row 100");
    fireEvent.click(screen.getByRole("menuitem", { name: "Row 100" }));
    expect(core.choose).toHaveBeenCalledWith(9, 100);
  });

  it("keeps two rows of files, or a shorter list whole, in a menu that is too tall", async () => {
    const { container } = await mounted(jumpList);
    // Two headings and two rows are over 64 px; the first part has no divider.
    expect(container.querySelector<HTMLElement>(".menu-files")?.style.minHeight).toBe("64px");
  });

  it("says it is painted only after two frames, so the core reveals a drawn card", async () => {
    const { core } = await mounted();
    expect(core.menuDrawn).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersToNextFrame();
    });
    expect(core.menuDrawn).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersToNextFrame();
    });
    expect(core.menuDrawn).toHaveBeenCalledWith(appMenu.seq);
  });

  it("waits for its own window, where the last menu's was shorter (KD-438)", async () => {
    const [width, height] = [window.innerWidth, window.innerHeight];
    const frames = () => {
      act(() => {
        for (let i = 0; i < 3; i++) vi.advanceTimersToNextFrame();
      });
    };
    const size = (wide: number, high: number) => {
      Object.assign(window, { innerWidth: wide, innerHeight: high });
      fireEvent(window, new Event("resize"));
    };
    try {
      const { core } = await mounted({ ...appMenu, width: 280, height: 348 });
      frames();
      size(280, 121);
      frames();
      size(256, 348);
      frames();
      expect(core.menuDrawn).not.toHaveBeenCalled();
      size(280, 348);
      expect(core.menuDrawn).not.toHaveBeenCalled();
      frames();
      expect(core.menuDrawn).toHaveBeenCalledExactlyOnceWith(appMenu.seq);
    } finally {
      Object.assign(window, { innerWidth: width, innerHeight: height });
    }
  });

  it("answers with the row chosen, and Esc answers nothing", async () => {
    const { core } = await mounted();
    fireEvent.click(screen.getByRole("menuitem", { name: /New window/ }));
    expect(core.choose).toHaveBeenLastCalledWith(appMenu.seq, 1);
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect(core.choose).toHaveBeenLastCalledWith(appMenu.seq, null);
  });

  it("focuses the first row when opened from the keyboard, else the card", async () => {
    const mouse = await mounted();
    expect(document.activeElement).toBe(screen.getByRole("menu"));
    mouse.unmount();
    await mounted({ ...appMenu, seq: 8, keyboard: true });
    expect(document.activeElement).toBe(rows()[0]);
  });

  it("moves between rows with the arrow keys, Home and End, wrapping round", async () => {
    await mounted();
    const menu = screen.getByRole("menu");
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(document.activeElement).toBe(rows()[0]);
    fireEvent.keyDown(menu, { key: "ArrowUp" });
    expect(document.activeElement).toBe(rows()[4]);
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(document.activeElement).toBe(rows()[0]);
    fireEvent.keyDown(menu, { key: "End" });
    expect(document.activeElement).toBe(rows()[4]);
    fireEvent.keyDown(menu, { key: "Home" });
    expect(document.activeElement).toBe(rows()[0]);
  });

  it("gives hover and the keyboard one highlight", async () => {
    await mounted();
    const row = rows()[2];
    if (!row) throw new Error("no row");
    fireEvent.pointerMove(row);
    expect(document.activeElement).toBe(row);
  });

  it("takes the tone the core read from what is behind it, and guard on a mixed patch", async () => {
    const { emit } = await mounted();
    const card = screen.getByRole("menu");
    expect(card.dataset.tone).toBe("light");
    expect(card.dataset.guarded).toBeUndefined();
    act(() => {
      emit({ ...appMenu, seq: 8, look: { dark: true, guard: 68 } });
    });
    expect(screen.getByRole("menu").dataset.tone).toBe("dark");
    expect(screen.getByRole("menu").style.getPropertyValue("--kd-guard")).toBe("68%");
  });

  it("closes when the core says so", async () => {
    const { emit } = await mounted();
    act(() => {
      emit(null);
    });
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("is drawn to the sizes the core sizes its window by", () => {
    // Vitest runs from the project root.
    const css = readFileSync("src/menu/Menu.css", "utf8");
    const rust = readFileSync("crates/core/src/menu.rs", "utf8");
    const dip = (name: string) => Number(new RegExp(`${name}: f64 = ([0-9.]+);`).exec(rust)?.[1]);
    const rule = (selector: string) => new RegExp(`\\n${selector} \\{([^}]*)\\}`).exec(css)?.[1] ?? "";
    // The card's border is inside the size the core gives it: the
    // list takes it back, or every menu would scroll (KD-088).
    const border = Number(/border: (\d+)px solid transparent/.exec(readFileSync("src/styles/glass.css", "utf8"))?.[1]);
    expect(border).toBe(1);
    expect(rule("\\.menu")).toMatch(new RegExp(`padding: ${String(dip("PADDING_DIP"))}px;`));
    expect(rule("\\.menu-list")).toMatch(new RegExp(`margin: -${String(border)}px 0;`));
    expect(rule("\\.menu")).toMatch(new RegExp(`border-radius: ${String(dip("RADIUS_DIP"))}px;`));
    expect(rule("\\.menu-row")).toMatch(new RegExp(`height: ${String(dip("ROW_DIP"))}px;`));
    // Heading: 8 above, a 14 px line, 4 below.
    expect(rule("\\.menu-heading")).toMatch(/padding: 8px 12px 4px;/);
    expect(8 + 14 + 4).toBe(dip("HEADING_DIP"));
    // Divider: 1 px with 4 px either side.
    expect(rule("\\.menu-divider")).toMatch(/height: 1px;\s+margin: 4px 0;/);
    expect(1 + 4 + 4).toBe(dip("DIVIDER_DIP"));
    expect(dip("WIDTH_DIP")).toBe(256);
  });
});

describe("More apps", () => {
  const more: MenuView = {
    ...appMenu,
    seq: 9,
    sections: [
      {
        heading: null,
        scrolls: true,
        items: [
          { id: 0, label: "Figma", icon: "none", hint: null },
          { id: 1, label: "Telegram", icon: "none", hint: null },
          { id: 2, label: "Slack", icon: "none", hint: null },
        ],
      },
    ],
    apps: [
      { id: 0, icon: "data:image/png;base64,AA==", running: true, active: true, attention: false, menu: 1000 },
      { id: 1, icon: null, running: true, active: false, attention: true, menu: 1001 },
      { id: 2, icon: null, running: false, active: false, attention: false, menu: 1002 },
    ],
  };

  it("lists each app as the dock would show it", async () => {
    await mounted(more);
    expect(screen.getAllByRole("menuitem").map((row) => row.getAttribute("aria-label"))).toEqual([
      "Figma, running, in front",
      "Telegram, running, wants attention",
      "Slack",
    ]);
    const [figma, telegram, slack] = screen.getAllByRole("menuitem");
    expect(figma?.querySelector("img")?.getAttribute("src")).toContain("data:image/png");
    expect(telegram?.querySelector(".menu-app-blank")?.textContent).toBe("T");
    expect(slack?.querySelector(".menu-dot")).toBeNull();
  });

  it("clicks an app, or opens its own menu with a right-click", async () => {
    const { core } = await mounted(more);
    fireEvent.click(screen.getByRole("menuitem", { name: /^Telegram/ }));
    expect(core.choose).toHaveBeenLastCalledWith(9, 1);
    fireEvent.contextMenu(screen.getByRole("menuitem", { name: "Slack" }));
    expect(core.choose).toHaveBeenLastCalledWith(9, 1002);
  });

  /** The list with app 1 closed and gone, and app 2 started. */
  const later: MenuView = {
    ...more,
    sections: more.sections.map((section) => ({ ...section, items: section.items.filter((item) => item.id !== 1) })),
    apps: more.apps.filter((app) => app.id !== 1).map((app) => (app.id === 2 ? { ...app, running: true } : app)),
  };

  it("follows the dock while it is open, with the keyboard on the same row (KD-085)", async () => {
    const { emit, core } = await mounted({ ...more, keyboard: true });
    fireEvent.keyDown(screen.getByRole("menu"), { key: "End" });
    const slack = screen.getByRole("menuitem", { name: "Slack" });
    expect(document.activeElement).toBe(slack);
    act(() => {
      emit(later);
    });
    expect(rows().map((row) => row.getAttribute("aria-label"))).toEqual(["Figma, running, in front", "Slack, running"]);
    expect(slack.querySelector(".menu-dot")).not.toBeNull();
    expect(document.activeElement).toBe(slack);
    fireEvent.click(slack);
    expect(core.choose).toHaveBeenLastCalledWith(9, 2);
  });

  it("keeps the keyboard in the list when the row it was on goes", async () => {
    const { emit } = await mounted({ ...more, keyboard: true });
    fireEvent.keyDown(screen.getByRole("menu"), { key: "ArrowDown" });
    expect(document.activeElement).toBe(screen.getByRole("menuitem", { name: /^Telegram/ }));
    act(() => {
      emit(later);
    });
    expect(document.activeElement).toBe(screen.getByRole("menu"));
    fireEvent.keyDown(screen.getByRole("menu"), { key: "ArrowDown" });
    expect(document.activeElement).toBe(rows()[0]);
  });
});

describe("the widgets without room (+3)", () => {
  const ink = "data:image/svg+xml,%3Csvg stroke%3D%22currentColor%22%2F%3E";
  const list: MenuView = {
    ...appMenu,
    seq: 9,
    sections: [
      {
        heading: null,
        scrolls: true,
        items: [
          { id: 3, label: "Weather", icon: "none", hint: null },
          { id: 5, label: "Quick launcher", icon: "none", hint: null },
          { id: 7, label: "Uptime", icon: "none", hint: null },
        ],
      },
    ],
    widgets: [
      { id: 3, icon: ink, value: "18°", menu: 1003, opens: true },
      { id: 5, icon: "data:image/svg+xml,%3Csvg fill%3D%22%2305BDBA%22%2F%3E", value: "", menu: 1005, opens: true },
      { id: 7, icon: ink, value: "3 days", menu: 1007, opens: false },
    ],
  };

  it("draws each with its icon, its name and what its tile says", async () => {
    await mounted(list);
    const [weather, launcher] = screen.getAllByRole("menuitem");
    expect(weather?.getAttribute("aria-label")).toBe("Weather, 18°");
    expect([...(weather?.querySelectorAll(".menu-label") ?? [])].map((one) => one.textContent)).toEqual(["Weather", "18°"]);
    expect(weather?.querySelector(".menu-mask")).not.toBeNull();
    // A logo keeps its own colours.
    expect(launcher?.getAttribute("aria-label")).toBe("Quick launcher");
    expect(launcher?.querySelector("img")).not.toBeNull();
  });

  it("chooses the widget with a click and its own menu with a right-click", async () => {
    const { core } = await mounted(list);
    const [weather] = screen.getAllByRole("menuitem");
    if (!weather) throw new Error("no row");
    fireEvent.click(weather);
    fireEvent.contextMenu(weather);
    expect(core.choose.mock.calls).toEqual([
      [9, 3],
      [9, 1003],
    ]);
  });

  // KD-639: Uptime's tile only shows, so its row does too.
  it("has no press on a row that opens nothing, but keeps its menu", async () => {
    const { core } = await mounted(list);
    const [weather, , uptime] = screen.getAllByRole("menuitem");
    if (!weather || !uptime) throw new Error("no row");
    expect(weather.tagName).toBe("BUTTON");
    expect(weather.getAttribute("aria-disabled")).toBeNull();
    expect(uptime.tagName).not.toBe("BUTTON");
    expect(uptime.getAttribute("aria-disabled")).toBe("true");
    expect(uptime.getAttribute("aria-label")).toBe("Uptime, 3 days");
    // The pointer lights no row there, and leaves none lit behind it.
    fireEvent.pointerMove(weather);
    expect(document.activeElement).toBe(weather);
    fireEvent.pointerMove(uptime);
    expect(document.activeElement).toBe(screen.getByRole("menu"));
    fireEvent.click(uptime);
    fireEvent.keyDown(uptime, { key: "Enter" });
    expect(core.choose).not.toHaveBeenCalled();
    fireEvent.contextMenu(uptime);
    expect(core.choose.mock.calls).toEqual([[9, 1007]]);
  });

  it("reaches it with the arrows", async () => {
    await mounted(list);
    const [, launcher, uptime] = screen.getAllByRole("menuitem");
    launcher?.focus();
    fireEvent.keyDown(launcher ?? document.body, { key: "ArrowDown" });
    expect(document.activeElement).toBe(uptime);
  });
});
