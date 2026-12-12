import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MenuCore, MenuView } from "../ipc/core";
import { Menu } from "./Menu";
import { readFileSync } from "node:fs";

/** The app menu as Figma draws it: Recent, then the app, then Close. */
const appMenu: MenuView = {
  seq: 7,
  keyboard: false,
  solid: false,
  look: { dark: false, guard: false },
  sections: [
    {
      heading: "Recent",
      items: [
        { id: 100, label: "notes.txt", icon: "document", hint: null },
        { id: 101, label: "todo.txt", icon: "document", hint: null },
      ],
    },
    {
      heading: null,
      items: [
        { id: 1, label: "New window", icon: "desktop", hint: null },
        { id: 3, label: "Unpin from dock", icon: "pin", hint: null },
      ],
    },
    { heading: null, items: [{ id: 4, label: "Close window", icon: "dismiss", hint: "Alt + F4" }] },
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
      "Close windowAlt + F4",
    ]);
    expect(container.querySelector(".menu-row .menu-icon")?.getAttribute("data-icon")).toBe("document");
    // Named by the label alone; the hint is its shortcut.
    const close = screen.getByRole("menuitem", { name: "Close window" });
    expect(close.getAttribute("aria-keyshortcuts")).toBe("Alt+F4");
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
    expect(card.dataset.guard).toBeUndefined();
    act(() => {
      emit({ ...appMenu, seq: 8, look: { dark: true, guard: true } });
    });
    expect(screen.getByRole("menu").dataset.tone).toBe("dark");
    expect(screen.getByRole("menu").dataset.guard).toBe("true");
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
    expect(rule("\\.menu")).toMatch(new RegExp(`padding: ${String(dip("PADDING_DIP"))}px;`));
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
