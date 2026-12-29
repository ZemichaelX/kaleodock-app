import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import type { SwitcherCore, SwitcherView } from "../ipc/core";
import { Switcher, SwitcherPopup } from "./Switcher";
import type { SwitcherProps, SwitcherWindow } from "./Switcher";

const look = { dark: false, guard: 0 };

const windows: SwitcherWindow[] = [
  { id: "1", title: "Pricing - Fieldnote", app: "Chrome", icon: "data:image/png;base64,AA==", picture: true, width: 269, height: 168 },
  { id: "2", title: "pricing-page.tsx - kaleodock-site", app: "Visual Studio Code", icon: "data:image/png;base64,AA==", picture: false, width: 269, height: 168 },
  { id: "3", title: "Kaleo Dock - Hero v5", app: "Figma", picture: false, width: 336, height: 98 },
];
const inOneRow = [{ from: 0, windows }];
const props: SwitcherProps = { rows: inOneRow, count: 3, selected: 1, filter: "", total: 3, width: 942, picture: 168, look };

function show(more: Partial<SwitcherProps> = {}) {
  return render(<Switcher {...props} {...more} />);
}

describe("Switcher", () => {
  it("lists the open windows in a list box with the chosen one named", () => {
    show();
    const list = screen.getByRole("listbox", { name: "Open windows" });
    const options = within(list).getAllByRole("option");
    expect(options.map((option) => option.textContent)).toEqual(windows.map((window) => window.title));
    const chosen = within(list).getByRole("option", { selected: true });
    expect(chosen.getAttribute("aria-label")).toBe("pricing-page.tsx - kaleodock-site, Visual Studio Code");
    expect(list.getAttribute("aria-activedescendant")).toBe(chosen.id);
    expect(screen.queryByText(/ of 3$/)).toBeNull();
  });

  // KD-418: the line of instructions went from the card.
  it("tells Narrator what the keys do, and nobody else", () => {
    show();
    // KD-259: keys are written as "Shift+F6" is elsewhere, without spaces.
    expect(screen.getByRole("dialog").getAttribute("aria-description")).toContain("Shift+Tab to go back");
    expect(screen.queryByText(/Shift/)).toBeNull();
  });

  it("gives each picture its window's own shape, on a card as wide as it is told", () => {
    show();
    expect(screen.getByRole("dialog").style.width).toBe("942px");
    const boxes = [...document.querySelectorAll<HTMLElement>(".switcher-thumb")];
    expect(boxes.map(({ style }) => [style.width, style.height])).toEqual([["269px", "168px"], ["269px", "168px"], ["336px", "98px"]]);
    for (const space of document.querySelectorAll<HTMLElement>(".switcher-space")) expect(space.style.height).toBe("168px");
  });

  // KD-345: a plain box stood where each window should be.
  it("leaves the box to Windows for a picture and shows the icon of a window without one in it, large", () => {
    show();
    const boxes = screen.getAllByRole("option").map((option) => option.querySelector<HTMLElement>(".switcher-thumb"));
    expect(boxes.map((box) => box?.dataset.picture)).toEqual(["1", undefined, undefined]);
    expect(boxes.map((box) => box?.querySelector("img")?.width)).toEqual([undefined, 48, undefined]);
  });

  it("moves the selection when told", () => {
    const { rerender } = show();
    rerender(<Switcher {...props} selected={2} />);
    const chosen = screen.getByRole("option", { selected: true });
    expect(chosen.getAttribute("aria-label")).toBe("Kaleo Dock - Hero v5, Figma");
    expect(screen.getAllByRole("option", { selected: false })).toHaveLength(2);
  });

  // Which rows are in view is the core's (kaleo_core::switcher_rows).
  it("shows the rows it is given and says which windows are in them", () => {
    const many = (from: number, count: number) => ({
      from,
      windows: Array.from({ length: count }, (_, at) => ({ id: String(from + at), title: `Window ${String(from + at + 1)}`, app: "App", width: 186, height: 116 })),
    });
    const { rerender } = show({ rows: [many(6, 6), many(12, 5)], count: 19, total: 19, selected: 12 });
    const options = screen.getAllByRole("option");
    expect(options).toHaveLength(11);
    const chosen = screen.getByRole("option", { selected: true });
    expect([chosen.textContent, chosen.getAttribute("aria-posinset"), chosen.getAttribute("aria-setsize")]).toEqual(["Window 13", "13", "19"]);
    expect(screen.getByRole("listbox").getAttribute("aria-activedescendant")).toBe(chosen.id);
    screen.getByText("7 to 17 of 19");
    rerender(<Switcher {...props} rows={[many(0, 6)]} count={6} total={6} selected={0} />);
    expect(screen.queryByText(/ to /)).toBeNull();
  });

  it("shows the filter and how many windows it lets through", () => {
    show({ rows: [{ from: 0, windows: windows.slice(2) }], count: 1, selected: 0, filter: "fig" });
    screen.getByText("fig");
    expect(screen.getAllByRole("option")).toHaveLength(1);
    screen.getByText("1 of 3");
  });

  it("says when nothing matches", () => {
    show({ rows: [], count: 0, selected: 0, filter: "xyz" });
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(screen.getByRole("status").textContent).toContain("No windows match “xyz”");
    screen.getByText(/Backspace to edit/);
  });

  it("takes the tone it is given", () => {
    show({ look: { dark: true, guard: 0 } });
    const dialog = screen.getByRole("dialog", { name: "Switch windows" });
    expect(dialog.getAttribute("data-tone")).toBe("dark");
  });
});

describe("the switcher's styles", () => {
  const css = readFileSync("src/switcher/Switcher.css", "utf8");
  const rule = (selector: string) => new RegExp(`${selector.replaceAll(/[.[\]="]/g, "\\$&")} \\{([^}]*)\\}`).exec(css)?.[1] ?? "";

  // base.css lights up an option under the pointer: a second card looked chosen.
  it("lights no card up under a pointer that rests there", () => {
    expect(css).not.toMatch(/\.switcher-card:hover/);
    expect(rule(".switcher-close")).toContain("display: none;");
    expect(rule(".switcher-card[data-pointed]:hover .switcher-close")).toContain("display: grid;");
  });

  // The core counts with these (kaleo_core::switcher_rows).
  it("has the sizes the core lays out with", () => {
    const rust = readFileSync("crates/core/src/switcher_rows.rs", "utf8");
    const core = (name: string) => new RegExp(`const ${name}: f64 = ([^;]+);`).exec(rust)?.[1];
    expect(core("PADDING")).toBe("16.0");
    expect(rule(".switcher")).toMatch(/gap: 14px;\s[\s\S]*padding: 15px;/);
    expect(core("GAP")).toBe("12.0");
    expect(rule(".switcher-rows")).toContain("gap: 12px;");
    expect(rule(".switcher-row")).toContain("gap: 12px;");
    expect(core("INSET")).toBe("8.0");
    expect(rule(".switcher-card")).toMatch(/padding: 6px;\s*border: 2px solid/);
    expect(core("NARROWEST")).toBe("148.0");
    expect(rule(".switcher-card")).toContain("min-width: 148px;");
    expect(core("HEAD")).toBe("28.0");
    expect(rule(".switcher-card")).toContain("gap: 8px;");
    expect(rule(".switcher-card-head")).toContain("height: 20px;");
    expect(core("FIELD")).toBe("40.0 + 14.0");
    expect(rule(".switcher-field")).toContain("height: 40px;");
    expect(core("NOTE")).toBe("14.0 + 14.0");
  });
});

describe("the mouse on the switcher", () => {
  const pointer = (more: Partial<SwitcherProps> = {}) => {
    const on = { onPoint: vi.fn(), onChoose: vi.fn(), onClose: vi.fn() };
    show({ ...on, ...more });
    return on;
  };
  const card = (at: number) => {
    const found = screen.getAllByRole("option")[at];
    if (!found) throw new Error(`no card ${String(at)}`);
    return found;
  };

  // KD-650: a nudge of the mouse while Alt was held took the choice from the keys.
  it("leaves the choice with the keys: once it has moved every card can show its close button, none is chosen", () => {
    const { onPoint } = pointer({ selected: 1, pointed: true });
    fireEvent.pointerMove(card(2));
    expect(onPoint).not.toHaveBeenCalled();
    expect(card(2).dataset.pointed).toBe("");
    expect(card(2).getAttribute("aria-selected")).toBe("false");
    expect(card(1).getAttribute("aria-selected")).toBe("true");
  });

  it("says that it moves on a card: only then has one a close button", () => {
    const { onPoint } = pointer({ selected: 1 });
    expect(card(1).dataset.pointed).toBeUndefined();
    fireEvent.pointerMove(card(1));
    expect(onPoint).toHaveBeenLastCalledWith("2", false);
  });

  it("chooses a window that is pressed before Alt is let go, and brings it forward on the click", () => {
    const { onPoint, onChoose } = pointer();
    fireEvent.pointerDown(card(0), { button: 0 });
    expect(onPoint).toHaveBeenLastCalledWith("1", true);
    expect(onChoose).not.toHaveBeenCalled();
    fireEvent.click(card(0));
    expect(onChoose).toHaveBeenCalledWith("1");
  });

  it("closes a window without choosing it", () => {
    const { onChoose, onClose } = pointer({ selected: 0, pointed: true });
    expect(card(0).dataset.pointed).toBe("");
    fireEvent.click(within(card(0)).getByRole("button", { name: "Close Pricing - Fieldnote" }));
    expect(onClose).toHaveBeenCalledWith("1");
    expect(onChoose).not.toHaveBeenCalled();
  });
});

describe("SwitcherPopup", () => {
  it("shows what the core sends and reports it laid out", async () => {
    let send: (view: SwitcherView | null) => void = () => undefined;
    const drawn = vi.fn(() => Promise.resolve());
    const core: SwitcherCore = {
      getSwitcher: () => Promise.resolve(null),
      onSwitcher: (listener) => {
        send = listener;
        return Promise.resolve(() => undefined);
      },
      switcherDrawn: drawn,
      pointSwitcher: vi.fn(() => Promise.resolve()),
      chooseInSwitcher: vi.fn(() => Promise.resolve()),
      closeInSwitcher: vi.fn(() => Promise.resolve()),
    };
    render(<SwitcherPopup core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    const view: SwitcherView = {
      seq: 7,
      rows: [
        {
          from: 0,
          windows: [
            { id: "1", title: "Inbox", app: "Mail", icon: null, picture: true, width: 269, height: 168 },
            { id: "2", title: "Notes.txt", app: "Notepad", icon: "data:image/png;base64,AA==", picture: false, width: 269, height: 168 },
          ],
        },
      ],
      count: 2,
      selected: 1,
      pointed: false,
      filter: "",
      total: 2,
      width: 614,
      picture: 168,
      look,
    };
    act(() => {
      send(view);
    });
    const chosen = screen.getByRole("option", { selected: true });
    expect(chosen.getAttribute("aria-label")).toBe("Notes.txt, Notepad");
    await vi.waitFor(() => {
      expect(drawn).toHaveBeenCalledWith(7, expect.any(Number), expect.any(Number), [
        { id: "1", x: 0, y: 0, width: 0, height: 0 },
      ], expect.any(Number));
    });
    fireEvent.pointerDown(chosen, { button: 0 });
    fireEvent.click(chosen);
    fireEvent.click(within(chosen).getByRole("button", { name: "Close Notes.txt" }));
    expect(core.pointSwitcher).toHaveBeenCalledWith("2", true);
    expect(core.chooseInSwitcher).toHaveBeenCalledExactlyOnceWith("2");
    expect(core.closeInSwitcher).toHaveBeenCalledWith("2");
    act(() => {
      send(null);
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
