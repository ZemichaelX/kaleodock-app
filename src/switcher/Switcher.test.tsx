import { act, render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import type { SwitcherCore, SwitcherView } from "../ipc/core";
import { Switcher, SwitcherPopup } from "./Switcher";
import type { SwitcherProps, SwitcherWindow } from "./Switcher";

const look = { dark: false, guard: 0 };

const windows: SwitcherWindow[] = [
  { id: "1", title: "Pricing - Fieldnote", app: "Chrome", icon: "data:image/png;base64,AA==", picture: true },
  { id: "2", title: "pricing-page.tsx - kaleodock-site", app: "Visual Studio Code", icon: "data:image/png;base64,AA==", picture: false },
  { id: "3", title: "Kaleo Dock - Hero v5", app: "Figma", picture: false },
];

function show(props: Partial<SwitcherProps> = {}) {
  return render(
    <Switcher windows={windows} selected={1} filter="" total={3} rows={3} look={look} {...props} />,
  );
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
    screen.getByText(/Let go of Alt to switch/);
    // KD-259: keys are written as "Shift+F6" is elsewhere, without spaces.
    expect(screen.getByText(/Let go of Alt to switch/).textContent).toContain("Shift+Tab to go back");
    expect(screen.queryByText("Filtering windows")).toBeNull();
  });

  // KD-345: a plain box stood where each window should be.
  it("leaves the box to Windows for a picture and shows a minimised window's icon in it, large", () => {
    show();
    const boxes = screen.getAllByRole("option").map((option) => option.querySelector<HTMLElement>(".switcher-thumb"));
    expect(boxes.map((box) => box?.dataset.picture)).toEqual(["1", undefined, undefined]);
    expect(boxes.map((box) => box?.querySelector("img")?.width)).toEqual([undefined, 40, undefined]);
  });

  it("moves the selection when told", () => {
    const { rerender } = show();
    rerender(<Switcher windows={windows} selected={2} filter="" total={3} rows={3} look={look} />);
    const chosen = screen.getByRole("option", { selected: true });
    expect(chosen.getAttribute("aria-label")).toBe("Kaleo Dock - Hero v5, Figma");
    expect(screen.getAllByRole("option", { selected: false })).toHaveLength(2);
  });

  // The card was cut off with more windows than fit, the chosen one out of sight.
  it("shows the rows round the chosen window when not all fit, and says which", () => {
    const many = Array.from({ length: 17 }, (_, at) => ({ id: String(at + 1), title: `Window ${String(at + 1)}`, app: "App" }));
    const at = (selected: number) => <Switcher windows={many} selected={selected} filter="" total={17} rows={3} look={look} />;
    const { rerender } = render(at(1));
    const seen = () => {
      const chosen = screen.getByRole("option", { selected: true });
      expect(screen.getByRole("listbox").getAttribute("aria-activedescendant")).toBe(chosen.id);
      expect(chosen.getAttribute("aria-setsize")).toBe("17");
      const titles = screen.getAllByRole("option").map((option) => option.textContent);
      return [titles[0], titles.at(-1), chosen.textContent, chosen.getAttribute("aria-posinset"), screen.getByText(/ of 17$/).textContent];
    };
    expect(seen()).toEqual(["Window 1", "Window 12", "Window 2", "2", "1 to 12 of 17"]);
    rerender(at(12));
    expect(seen()).toEqual(["Window 5", "Window 16", "Window 13", "13", "5 to 16 of 17"]);
    // Back up: nothing moves until the chosen one would leave.
    rerender(at(5));
    expect(seen()).toEqual(["Window 5", "Window 16", "Window 6", "6", "5 to 16 of 17"]);
    rerender(at(16));
    expect(seen()).toEqual(["Window 9", "Window 17", "Window 17", "17", "9 to 17 of 17"]);
    rerender(at(0));
    expect(seen()).toEqual(["Window 1", "Window 12", "Window 1", "1", "1 to 12 of 17"]);
  });

  it("shows the filter and how many windows it lets through", () => {
    const figma = windows.slice(2);
    show({ windows: figma, selected: 0, filter: "fig" });
    screen.getByText("fig");
    screen.getByText("Filtering windows");
    expect(screen.getAllByRole("option")).toHaveLength(1);
    screen.getByText("1 of 3 windows. Backspace clears the filter.");
  });

  it("says when nothing matches", () => {
    show({ windows: [], selected: 0, filter: "xyz" });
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
    expect(rule(".switcher")).toContain("pointer-events: none;");
  });

  // KD-259: a card's rim (2) and padding (6) put its picture 8px in.
  it("puts the help line on the pictures' left edge", () => {
    expect(rule(".switcher-card")).toMatch(/padding: 6px;[\s\S]*border: 2px solid/);
    expect(rule(".switcher-hint")).toContain("padding: 0 8px;");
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
    };
    render(<SwitcherPopup core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    const view: SwitcherView = {
      seq: 7,
      windows: [
        { id: "1", title: "Inbox", app: "Mail", icon: null, picture: true },
        { id: "2", title: "Notes.txt", app: "Notepad", icon: "data:image/png;base64,AA==", picture: false },
      ],
      selected: 1,
      filter: "",
      total: 2,
      rows: 3,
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
      ]);
    });
    act(() => {
      send(null);
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
