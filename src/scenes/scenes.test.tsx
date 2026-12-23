import { readFileSync } from "node:fs";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { tokens } from "../design/tokens";
import type { SceneName, ScenesCore, ScenesView } from "./core";
import { SCENES, sceneTile } from "./core";
import { followScene } from "./follow";
import { ScenesPage } from "./ScenesPage";

const order: SceneName[] = ["focus", "game", "stream", "chill", "night", "code", "create"];
const desktop: ScenesView = {
  on: null,
  scenes: order.map((id) => ({ id, quiet: id === "stream" || id === "night" })),
  keys: true,
  taken: [],
  unsaved: null,
};

function fakeCore(view: ScenesView) {
  const heard: { tell?: (view: ScenesView) => void } = {};
  const core = {
    read: vi.fn(() => Promise.resolve(view)),
    listen: vi.fn((next: (view: ScenesView) => void) => {
      heard.tell = next;
      return Promise.resolve(() => undefined);
    }),
    turnOn: vi.fn(),
    setQuiet: vi.fn(),
    setKeys: vi.fn(),
  } satisfies ScenesCore;
  return { core, heard };
}

async function open(view = desktop) {
  const fake = fakeCore(view);
  render(<ScenesPage core={fake.core} dark={false} />);
  await act(async () => {
    await Promise.resolve();
  });
  return fake;
}

const row = (name: string) => screen.getByRole("group", { name });

describe("Settings > Scenes", () => {
  it("lists Desktop and the seven Scenes with their keys", async () => {
    await open();
    expect(screen.getAllByRole("group").map((one) => one.querySelector("p")?.textContent)).toEqual([
      "DesktopAlt+0",
      "FocusAlt+1",
      "GameAlt+2",
      "StreamAlt+3",
      "ChillAlt+4",
      "NightAlt+5",
      "CodeAlt+6",
      "CreateAlt+7",
    ]);
  });

  it("turns a Scene on, and shows it on once the core says so", async () => {
    const { core, heard } = await open();
    expect(within(row("Desktop")).getByText("On")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Turn on Code" }));
    expect(core.turnOn).toHaveBeenCalledWith("code");
    expect(within(row("Code")).queryByText("On")).toBeNull();
    act(() => {
      heard.tell?.({ ...desktop, on: "code" });
    });
    expect(within(row("Code")).getByText("On")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Back to Desktop" }));
    expect(core.turnOn).toHaveBeenLastCalledWith(null);
  });

  it("says why a switch that couldn't be saved wasn't made", async () => {
    const { heard } = await open({ ...desktop, on: "focus" });
    const why = "Kaleo Dock can’t save your settings. Check that the disk isn’t full.";
    const said = screen.getByRole("alert");
    expect(said.textContent).toBe("");
    act(() => {
      heard.tell?.({ ...desktop, on: "focus", unsaved: why });
    });
    expect(said.textContent).toBe(`Focus stayed on. ${why}`);
  });

  it("sets Do Not Disturb for one Scene in its options", async () => {
    const { core } = await open();
    expect(screen.queryByRole("switch", { name: "Do Not Disturb" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Night options" }));
    const quiet = screen.getByRole("switch", { name: "Do Not Disturb" });
    expect(quiet.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(quiet);
    expect(core.setQuiet).toHaveBeenCalledWith("night", false);
  });

  it("says when another app has a key, and shows none while they are off", async () => {
    const { core, heard } = await open({ ...desktop, taken: [3] });
    expect(within(row("Stream")).getByText("Alt+3 is another app’s")).toBeTruthy();
    fireEvent.click(screen.getByRole("switch", { name: "Scene shortcuts" }));
    expect(core.setKeys).toHaveBeenCalledWith(false);
    act(() => {
      heard.tell?.({ ...desktop, keys: false });
    });
    expect(within(row("Focus")).queryByText("Alt+1")).toBeNull();
  });

  it("names the widgets the core starts each Scene with", () => {
    const rust = readFileSync("crates/core/src/scenes.rs", "utf8");
    const names = readFileSync("crates/core/src/widgets.rs", "utf8");
    const list = /fn starts_with[\s\S]*?match self \{([\s\S]*?)\n {8}\}/.exec(rust)?.[1] ?? "";
    const starts = new Map<string, string>();
    for (const [, ids = "", first = "", second = ""] of list.matchAll(/(.*) => \[WidgetKind::(\w+), WidgetKind::(\w+)\]/g)) {
      const said = [first, second].map((kind) => new RegExp(`Self::${kind} => "([^"]+)"`).exec(names)?.[1]).join(" and ");
      for (const [, id = ""] of ids.matchAll(/Self::(\w+)/g)) starts.set(id.toLowerCase(), said);
    }
    expect(Object.fromEntries(starts)).toEqual(
      Object.fromEntries(order.map((id) => [id, SCENES[id].starts])),
    );
  });
});

describe("The Scene on a page", () => {
  it("has a colour for each, in the order of their keys", () => {
    expect(tokens.scenes).toEqual(order);
  });

  it("follows the Scene that is on, and the Desktop's look with none", async () => {
    const root = document.createElement("div");
    const { core, heard } = fakeCore({ ...desktop, on: "night" });
    await followScene(core, root);
    expect(root.dataset.scene).toBe("night");
    heard.tell?.(desktop);
    expect(root.dataset.scene).toBe("desktop");
  });

  it("keeps a switch heard while its first answer was on its way", async () => {
    const root = document.createElement("div");
    const { core, heard } = fakeCore({ ...desktop, on: "night" });
    core.read.mockImplementation(() => {
      heard.tell?.({ ...desktop, on: "chill" });
      return Promise.resolve({ ...desktop, on: "night" });
    });
    await followScene(core, root);
    expect(root.dataset.scene).toBe("chill");
  });

  it("is what the Island's tile says", () => {
    expect(sceneTile({ ...desktop, on: "focus" })).toEqual({ name: "Focus", keys: "Alt + 1" });
    expect(sceneTile(desktop)).toEqual({ name: "Desktop", keys: "Alt + 0" });
    expect(sceneTile({ ...desktop, on: "create", keys: false })).toEqual({ name: "Create", keys: "keys off" });
  });
});
