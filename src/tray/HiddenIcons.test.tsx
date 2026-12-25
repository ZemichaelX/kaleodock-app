import { act, fireEvent, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MirroredIcon } from "../ipc/core";
import { fakeIconCore } from "../test/fakeIcons";
import { forgetLastSizes, keepLastSize, lastSize } from "../notifications/lastSize";
import { HiddenIcons, hiddenCaption } from "./HiddenIcons";

const steam: MirroredIcon = { id: 3, name: "Steam", picture: "data:image/png;base64,AAAA", hidden: false, behind: false };
const slack: MirroredIcon = { id: 5, name: "Slack\n2 new messages", picture: null, hidden: true, behind: false };
const obs: MirroredIcon = { id: 6, name: "OBS", picture: null, hidden: true, behind: false };

async function mounted(icons: MirroredIcon[]) {
  const fake = fakeIconCore(icons);
  render(<HiddenIcons core={fake.core} />);
  await act(async () => {
    await Promise.resolve();
  });
  return fake;
}

describe("Hidden icons", () => {
  it("lists only the hidden icons, with how many there are", async () => {
    await mounted([steam, slack, obs]);
    const grid = screen.getByRole("group", { name: "Hidden icons" });
    const names = [...grid.querySelectorAll("button")].map((button) => button.getAttribute("aria-label"));
    expect(names).toEqual(["Slack, 2 new messages", "OBS"]);
    expect(screen.getByText("2")).toBeTruthy();
    expect(screen.getByText("Drag an icon onto the dock to pin it")).toBeTruthy();
  });

  it("has the icons the dock has no room for first, and hides one dropped here after them (KD-084)", async () => {
    const zoom: MirroredIcon = { ...steam, id: 8, name: "Zoom", behind: true };
    const { core, emitDrag } = await mounted([steam, zoom, slack, obs]);
    const grid = screen.getByRole("group", { name: "Hidden icons" });
    const names = [...grid.querySelectorAll("button")].map((button) => button.getAttribute("aria-label"));
    expect(names).toEqual(["Zoom", "Slack, 2 new messages", "OBS"]);
    expect(screen.getByText("3")).toBeTruthy();
    // Over its second well: the first of the hidden ones.
    act(() => {
      emitDrag({ id: 3, window: "hidden", x: 60, y: 0 });
    });
    expect(core.iconDropSlot).toHaveBeenLastCalledWith({ hidden: true, index: 0 });
    expect([...grid.children].map((cell) => cell.className)).toEqual(["hidden-icon", "hidden-place", "hidden-icon", "hidden-icon"]);
  });

  it("forwards a click and the right button to the app", async () => {
    const { core } = await mounted([slack]);
    const icon = screen.getByRole("button", { name: "Slack, 2 new messages" });
    fireEvent.click(icon);
    fireEvent.contextMenu(icon);
    fireEvent.keyDown(icon, { key: "F10", shiftKey: true });
    expect(core.clickTrayIcon.mock.calls).toEqual([
      [5, false],
      [5, true],
      [5, true],
    ]);
  });

  it("moves an icon one place with Alt+Shift and an arrow, and on from the last back into the dock", async () => {
    const { core } = await mounted([steam, slack, obs]);
    fireEvent.keyDown(screen.getByRole("button", { name: "Slack, 2 new messages" }), {
      key: "ArrowRight",
      altKey: true,
      shiftKey: true,
    });
    expect(core.placeTrayIcon).toHaveBeenLastCalledWith(5, { hidden: true, index: 1 });
    fireEvent.keyDown(screen.getByRole("button", { name: "OBS" }), { key: "ArrowDown", altKey: true, shiftKey: true });
    expect(core.placeTrayIcon).toHaveBeenLastCalledWith(6, { hidden: false, index: 0 });
    expect(screen.getByRole("status").textContent).toBe("OBS in the dock, 1 of 2");
  });

  it("shows an icon dragged in from the dock as a place, says where, and asks to hide it by name", async () => {
    const fake = await mounted([steam, slack, obs]);
    act(() => {
      fake.emitDrag({ id: 3, window: "hidden", x: 0, y: 0 });
    });
    const grid = screen.getByRole("group", { name: "Hidden icons" });
    expect(grid.querySelectorAll(".hidden-place")).toHaveLength(1);
    expect(grid.firstElementChild?.className).toBe("hidden-place");
    expect(fake.core.iconDropSlot).toHaveBeenLastCalledWith({ hidden: true, index: 0 });
    expect(screen.getByText("Drop here to hide Steam")).toBeTruthy();
    expect(screen.getByText("3")).toBeTruthy();
    expect(document.querySelector(".icon-ghost")).toBeTruthy();
    act(() => {
      fake.emitDrag(null);
    });
    expect(grid.querySelectorAll(".hidden-place")).toHaveLength(0);
    expect(document.querySelector(".icon-ghost")).toBeNull();
    expect(fake.core.iconDropSlot).toHaveBeenLastCalledWith(null);
  });

  it("ignores a drag over the dock", async () => {
    const fake = await mounted([steam, slack]);
    act(() => {
      fake.emitDrag({ id: 5, window: "dock", x: 0, y: 0 });
    });
    expect(document.querySelector(".hidden-place")).toBeNull();
    expect(fake.core.iconDropSlot).not.toHaveBeenCalled();
  });

  it("says what a drag does, and what to do when it is empty", () => {
    expect(hiddenCaption(0, null)).toBe("Drag an icon here to hide it");
    expect(hiddenCaption(4, { name: "Slack", out: true })).toBe("Drop on the dock to pin Slack");
    expect(hiddenCaption(4, { name: "Xbox", out: false })).toBe("Drop here to hide Xbox");
  });

  it("marks a glyph that is faint on a list of its tone, for the list to back it (KD-192)", async () => {
    const picture = "data:image/png;base64,AAAA";
    const pale: MirroredIcon = { id: 21, name: "Pale", picture, hidden: true, behind: false, listFaint: "light" };
    const inky: MirroredIcon = { id: 22, name: "Inky", picture, hidden: true, behind: false, listFaint: "dark" };
    const many: MirroredIcon = { id: 23, name: "Many colours", picture, hidden: true, behind: false, well: "dark" };
    await mounted([pale, inky, many]);
    const grid = screen.getByRole("group", { name: "Hidden icons" });
    const pictures = [...grid.querySelectorAll(".hidden-picture")];
    expect(pictures.map((img) => img.getAttribute("data-faint"))).toEqual(["light", "dark", null]);
    // The dock's own well is not the list's: the list is another ground.
    expect(pictures.map((img) => img.getAttribute("data-well"))).toEqual([null, null, null]);
    // Backed by the tone's own ink, only on a list of the tone it is faint on.
    const css = readFileSync("src/tray/HiddenIcons.css", "utf8");
    expect(css).toMatch(
      /\[data-tone="light"\] \.hidden-picture:is\(\[data-faint="light"\], \[data-faint="both"\]\),\s*\[data-tone="dark"\] \.hidden-picture:is\(\[data-faint="dark"\], \[data-faint="both"\]\) \{[^}]*padding: 2px;[^}]*background: var\(--kd-ink-primary\);/,
    );
  });

  it("is Figma's 216 px panel with three 40 px wells a row, 8 px apart", () => {
    const css = readFileSync("src/tray/HiddenIcons.css", "utf8");
    expect(css).toMatch(/\.cc-hidden \{\s+width: 216px;/);
    expect(css).toMatch(/\.hidden-grid \{[^}]*grid-template-columns: repeat\(3, 40px\);[^}]*gap: 8px;/);
    expect(css).toMatch(/\.hidden-icon \{[^}]*border-radius: 8px;[^}]*background: var\(--kd-fill-well\);/);
    const drag = readFileSync("src/tray/IconDrag.css", "utf8");
    expect(drag).toMatch(/border: 1px dashed var\(--kd-ink-tertiary\);/);
    expect(drag).toMatch(/\.icon-ghost \{[^}]*border-radius: 12px;[^}]*background: var\(--kd-page-raised\);/);
  });
});

describe("Hidden icons with more than fits, and before they answer (KD-115)", () => {
  const many = (count: number): MirroredIcon[] =>
    Array.from({ length: count }, (_, at) => ({
      id: at + 10,
      name: `App ${String(at)}`,
      picture: null,
      hidden: true,
      behind: false,
    }));

  /** A core whose icons come only when `answer` is called. */
  function late(icons: MirroredIcon[]) {
    const fake = fakeIconCore(icons);
    let answer: (icons: MirroredIcon[]) => void = () => undefined;
    const core = {
      ...fake.core,
      getTrayIcons: () =>
        new Promise<MirroredIcon[]>((resolve) => {
          answer = resolve;
        }),
    };
    return {
      core,
      answer: async () => {
        await act(async () => {
          answer(icons);
          await Promise.resolve();
        });
      },
    };
  }

  beforeEach(() => {
    forgetLastSizes();
  });

  it("is never taller than the room beside the dock: the icons scroll inside, the title and caption stay", () => {
    const css = readFileSync("src/tray/HiddenIcons.css", "utf8");
    expect(css).toMatch(/\.cc\.cc-hidden \{[^}]*max-height: var\(--panel-room, none\);/);
    expect(css).toMatch(/\.hidden-icons \{[^}]*flex: 0 1 auto;[^}]*min-height: 0;/);
    expect(css).toMatch(/\.hidden-icons > :not\(\.hidden-rows\) \{\s+flex: none;/);
    const shared = readFileSync("src/notifications/halfRow.css", "utf8");
    expect(shared).toMatch(/\.half-row-list \{[^}]*min-height: 0;[^}]*overflow-y: auto;/);
    expect(shared).toMatch(/\.half-row-list::-webkit-scrollbar \{\s+width: 3px;/);
  });

  it("draws all 90 icons inside the box that scrolls, as tab stops in their order", async () => {
    await mounted(many(90));
    const rows = document.querySelector(".hidden-rows.half-row-list");
    expect(rows).not.toBeNull();
    const buttons = [...(rows?.querySelectorAll<HTMLButtonElement>("button.hidden-icon") ?? [])];
    expect(buttons).toHaveLength(90);
    expect(buttons.every((button) => button.tabIndex === 0)).toBe(true);
    // The title and the caption are beside the box, not in it.
    expect(rows?.querySelector(".hidden-title, .hidden-caption")).toBeNull();
  });

  it("opens at the last size while the icons are on the way, with no count and no wrong caption", async () => {
    keepLastSize("hidden-icons", { height: 136, count: 9 });
    const { core, answer } = late(many(9));
    render(<HiddenIcons core={core} />);
    await act(async () => {
      await Promise.resolve();
    });
    const rows = document.querySelector<HTMLElement>(".hidden-rows");
    expect(rows?.style.height).toBe("136px");
    expect(rows?.getAttribute("aria-busy")).toBe("true");
    // Not "0", and not the line for an empty panel.
    expect(document.querySelector(".hidden-count")).toBeNull();
    expect(document.querySelector(".hidden-caption")?.textContent).toBe("Drag an icon onto the dock to pin it");

    await answer();
    expect(rows?.style.height).toBe("");
    expect(rows?.getAttribute("aria-busy")).toBeNull();
    expect(document.querySelector(".hidden-count")?.textContent).toBe("9");
  });

  it("holds no height the first time, or when it was empty the last time", () => {
    const first = late(many(3));
    const { unmount } = render(<HiddenIcons core={first.core} />);
    expect(document.querySelector<HTMLElement>(".hidden-rows")?.style.height).toBe("");
    expect(document.querySelector(".hidden-count")).toBeNull();
    unmount();

    keepLastSize("hidden-icons", { height: 1, count: 0 });
    const second = late([]);
    render(<HiddenIcons core={second.core} />);
    expect(document.querySelector<HTMLElement>(".hidden-rows")?.style.height).toBe("");
    expect(document.querySelector(".hidden-caption")?.textContent).toBe("Drag an icon here to hide it");
  });

  it("keeps the size and how many there were for the next opening once they have answered", async () => {
    // jsdom lays nothing out: the box says it is three rows tall.
    const box = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(136);
    await mounted(many(7));
    box.mockRestore();
    expect(lastSize("hidden-icons")).toEqual({ height: 136, count: 7 });
  });
});
