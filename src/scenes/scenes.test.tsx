import { readFileSync } from "node:fs";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { tokens } from "../design/tokens";
import type { SceneName, ScenesCore, ScenesView, SceneWhen } from "./core";
import { SCENES, sceneTile } from "./core";
import { followScene } from "./follow";
import { ScenesPage } from "./ScenesPage";
import type { WallpapersView } from "../wallpapers/core";
import { sampleWallpapers } from "../wallpapers/sample";

const order: SceneName[] = ["focus", "game", "stream", "chill", "night", "code", "create"];
const desktop: ScenesView = {
  on: null,
  byItself: false,
  games: true,
  scenes: order.map((id) => ({ id, quiet: id === "stream" || id === "night", when: null })),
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
    setWhen: vi.fn(),
    setGames: vi.fn(),
    apps: vi.fn(() =>
      Promise.resolve([
        { key: "path:code", name: "Editor" },
        { key: "path:draw", name: "Sketches" },
      ]),
    ),
  } satisfies ScenesCore;
  return { core, heard };
}

const here = { locale: "en-GB", hour12: false };

async function open(view = desktop, asks: WallpapersView["asks"] = null, region = here) {
  const wallpapers = {
    read: () => Promise.resolve({ ...sampleWallpapers, asks }),
    listen: () => Promise.resolve(() => undefined),
    change: vi.fn(),
  };
  const fake = { ...fakeCore(view), wallpapers };
  render(<ScenesPage core={fake.core} wallpapers={wallpapers} dark={false} region={region} />);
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

  it("asks about a wallpaper that can't come back, where Scenes are turned on", async () => {
    const { wallpapers } = await open(desktop, "spotlight");
    expect(screen.getByText("Let Scenes change your wallpaper?")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Keep mine" }));
    expect(wallpapers.change).toHaveBeenCalledWith({ inScenes: false });
  });

  it("asks nothing about the wallpaper otherwise", async () => {
    await open();
    expect(screen.queryByText("Let Scenes change your wallpaper?")).toBeNull();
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

  it("keeps the focus in the row when its button and its chip take each other's place", async () => {
    const { heard } = await open();
    const tell = (on: SceneName | null) => {
      act(() => {
        heard.tell?.({ ...desktop, on });
      });
    };
    screen.getByRole("button", { name: "Turn on Code" }).focus();
    tell("code");
    expect(document.activeElement).toBe(within(row("Code")).getByText("On"));
    // Off again, by its key: back to the button.
    tell(null);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Turn on Code" }));
    // One that turns on elsewhere takes no focus.
    tell("night");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Turn on Code" }));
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
    expect(screen.queryByRole("switch", { name: "Do not disturb" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Night options" }));
    const quiet = screen.getByRole("switch", { name: "Do not disturb" });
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

  const withWhen = (id: SceneName, when: SceneWhen): ScenesView => ({
    ...desktop,
    scenes: desktop.scenes.map((one) => (one.id === id ? { ...one, when } : one)),
  });

  it("turns a Scene on with an app, once one is chosen", async () => {
    // Create has the drawing app already.
    const { core } = await open(withWhen("create", { kind: "app", key: "path:draw", name: "Sketches" }));
    expect(within(row("Create")).getByText(/On with Sketches\./)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Code options" }));
    fireEvent.click(screen.getByRole("radio", { name: "With an app" }));
    await act(async () => {
      await Promise.resolve();
    });
    expect(core.setWhen).not.toHaveBeenCalled();
    const list = screen.getByRole("combobox", { name: "App" });
    expect(within(list).getAllByRole("option").map((one) => one.textContent)).toEqual(["Choose an app", "Editor"]);
    fireEvent.change(list, { target: { value: "path:code" } });
    expect(core.setWhen).toHaveBeenCalledWith("code", { kind: "app", key: "path:code", name: "Editor" });
  });

  it("keeps an app that isn't in the dock now", async () => {
    await open(withWhen("code", { kind: "app", key: "path:old", name: "Old editor" }));
    fireEvent.click(screen.getByRole("button", { name: "Code options" }));
    expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "App" }).value).toBe("path:old");
  });

  // KD-173: Windows' regional format, not the language of the page.
  it.each([
    ["en-US", true, "10:00 PM", "7:00 AM"],
    ["en-US", false, "22:00", "07:00"],
    ["de-DE", false, "22:00", "07:00"],
    ["da-DK", false, "22.00", "07.00"],
  ])("writes a Scene's times as the clock tile does in %s (12 hours: %s)", async (locale, hour12, from, to) => {
    await open(withWhen("night", { kind: "time", from: 1320, to: 420 }), null, { locale, hour12 });
    expect(row("Night").textContent.replace(/\s/g, " ")).toContain(`On from ${from} to ${to}.`);
  });

  it("turns a Scene on at a time, and saves no half-typed one", async () => {
    const { core, heard } = await open();
    fireEvent.click(screen.getByRole("button", { name: "Night options" }));
    fireEvent.click(screen.getByRole("radio", { name: "At a time" }));
    const when: SceneWhen = { kind: "time", from: 1320, to: 420 };
    expect(core.setWhen).toHaveBeenCalledWith("night", when);
    act(() => {
      heard.tell?.(withWhen("night", when));
    });
    expect(within(row("Night")).getByText(/On from 22:00 to 07:00\./)).toBeTruthy();
    expect(screen.getByText(/, the next day\./)).toBeTruthy();
    const from = screen.getByLabelText("From");
    fireEvent.change(from, { target: { value: "" } });
    fireEvent.blur(from);
    expect(core.setWhen).toHaveBeenCalledTimes(1);
    expect((from as HTMLInputElement).value).toBe("22:00");
    fireEvent.change(from, { target: { value: "21:30" } });
    fireEvent.blur(from);
    expect(core.setWhen).toHaveBeenLastCalledWith("night", { ...when, from: 1290 });
    fireEvent.click(screen.getByRole("radio", { name: "Never" }));
    expect(core.setWhen).toHaveBeenLastCalledWith("night", null);
  });

  // What Windows' field reports, key by key, for 11 30 PM over 10:00 PM.
  const keys = ["13:00", "23:00", "23:03", "23:30"];

  it("saves a time once it is typed, not at every key", async () => {
    const when: SceneWhen = { kind: "time", from: 1320, to: 420 };
    const { core, heard } = await open(withWhen("night", when));
    fireEvent.click(screen.getByRole("button", { name: "Night options" }));
    const from = screen.getByLabelText<HTMLInputElement>("From");
    for (const value of keys) {
      fireEvent.change(from, { target: { value } });
      expect(from.value).toBe(value);
      // Other news arrives meanwhile, as any switch brings.
      act(() => {
        heard.tell?.({ ...withWhen("night", when), taken: [3] });
      });
      expect(from.value).toBe(value);
    }
    expect(core.setWhen).not.toHaveBeenCalled();
    fireEvent.keyDown(from, { key: "Enter" });
    fireEvent.blur(from);
    expect(core.setWhen.mock.calls).toEqual([["night", { ...when, from: 1410 }]]);
    expect(from.value).toBe("23:30");
    // The other one right after, before the core has answered.
    const to = screen.getByLabelText<HTMLInputElement>("To");
    fireEvent.change(to, { target: { value: "06:15" } });
    fireEvent.blur(to);
    expect(core.setWhen).toHaveBeenLastCalledWith("night", { kind: "time", from: 1410, to: 375 });
  });

  it("goes back to the saved time when a new one couldn't be saved", async () => {
    const saved = withWhen("night", { kind: "time", from: 1320, to: 420 });
    const { heard } = await open(saved);
    fireEvent.click(screen.getByRole("button", { name: "Night options" }));
    const from = screen.getByLabelText<HTMLInputElement>("From");
    fireEvent.change(from, { target: { value: "23:30" } });
    fireEvent.blur(from);
    act(() => {
      heard.tell?.({ ...saved });
    });
    expect(from.value).toBe("22:00");
  });

  it("asks about full-screen games for Game only", async () => {
    const { core } = await open();
    fireEvent.click(screen.getByRole("button", { name: "Focus options" }));
    expect(screen.queryByRole("switch", { name: "Full-screen games" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Game options" }));
    fireEvent.click(screen.getByRole("switch", { name: "Full-screen games" }));
    expect(core.setGames).toHaveBeenCalledWith(false);
  });

  it("says when a Scene turned on by itself", async () => {
    await open({ ...desktop, on: "game", byItself: true });
    expect(within(row("Game")).getByText("Turned on by itself, and goes off by itself.")).toBeTruthy();
  });

  it("names the widgets the core starts each Scene with", () => {
    const rust = readFileSync("crates/core/src/scenes.rs", "utf8");
    const begin = readFileSync("crates/core/src/scenes/begin.rs", "utf8");
    const names = readFileSync("crates/core/src/widgets.rs", "utf8") + readFileSync("crates/core/src/online/kinds.rs", "utf8");
    const desk = (id: string) => {
      const kinds = new RegExp(`Self::${id} => &\\[(WidgetKind::[^\\]]+)\\]`).exec(begin)?.[1] ?? "";
      return [...kinds.matchAll(/WidgetKind::(\w+)/g)].map(([, kind = ""]) => kind);
    };
    const name = (kind: string) => new RegExp(`(?:Self|K)::${kind} => "([^"]+)"`).exec(names)?.[1] ?? kind;
    const list = /fn starts_with[\s\S]*?match self \{([\s\S]*?)\n {8}\}/.exec(rust)?.[1] ?? "";
    const starts = new Map<string, string>();
    for (const [, ids = "", first = "", second = ""] of list.matchAll(/(.*) => \[WidgetKind::(\w+), WidgetKind::(\w+)\]/g)) {
      for (const [, id = ""] of ids.matchAll(/Self::(\w+)/g)) {
        const all = [first, second, ...desk(id)].map(name);
        starts.set(id.toLowerCase(), `${all.slice(0, -1).join(", ")} and ${all.at(-1) ?? ""}`);
      }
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
