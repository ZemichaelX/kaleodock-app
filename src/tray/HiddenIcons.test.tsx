import { act, fireEvent, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { MirroredIcon } from "../ipc/core";
import { fakeIconCore } from "../test/fakeIcons";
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
