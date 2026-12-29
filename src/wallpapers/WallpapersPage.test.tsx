import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import "../design/allIcons";
import type { WallpapersCore, WallpapersView } from "./core";
import { sampleWallpapers } from "./sample";
import { WallpapersPage } from "./WallpapersPage";

afterEach(cleanup);

async function open(view: WallpapersView = sampleWallpapers) {
  const heard: { tell?: (view: WallpapersView) => void } = {};
  const core = {
    read: vi.fn(() => Promise.resolve(view)),
    listen: vi.fn((next: (view: WallpapersView) => void) => {
      heard.tell = next;
      return Promise.resolve(() => undefined);
    }),
    change: vi.fn(),
    chooseFolder: vi.fn(),
    picture: vi.fn((id: string | null) =>
      Promise.resolve(`data:,${id ?? "folder"}`),
    ),
  } satisfies WallpapersCore;
  // Awaited, so the answers have arrived.
  await act(async () => {
    render(<WallpapersPage core={core} />);
    await Promise.resolve();
  });
  return {
    core,
    tell: (next: WallpapersView) => {
      act(() => heard.tell?.(next));
    },
  };
}

const folder = {
  path: "D:\\Pictures\\Fieldnote",
  state: { pictures: { count: 24, online: 0 } },
  picture: "dunes.jpg",
} as const;

/** The desktop shows the user's folder. */
function withFolder(
  change: Partial<NonNullable<WallpapersView["folder"]>> = {},
): WallpapersView {
  return {
    ...sampleWallpapers,
    folder: { ...folder, ...change },
    scenes: sampleWallpapers.scenes.map((one) =>
      one.scene === "desktop" ? { ...one, id: null, folder: true } : one,
    ),
  };
}

describe("the Wallpapers page", () => {
  it("picks for the Scene that is chosen, and for no other", async () => {
    const { core } = await open();
    fireEvent.click(screen.getByRole("radio", { name: "Focus" }));
    fireEvent.click(screen.getByRole("button", { name: /Moss/ }));
    expect(core.change.mock.calls).toEqual([
      [{ pick: { scene: "focus", id: "focus/2" } }],
    ]);
  });

  it("marks what the Scene shows and lists its own set first", async () => {
    await open();
    fireEvent.click(screen.getByRole("radio", { name: "Night" }));
    const pressed = screen.getAllByRole("button", { pressed: true });
    expect(pressed.map((one) => one.textContent)).toEqual(["Lantern"]);
    expect(screen.getAllByRole("heading", { level: 2 })[0]?.textContent).toBe("Night");
  });

  // The owner's PC, 25 December: with Stream on, the page opened on the
  // desktop, a pick downloaded and nothing on the screen changed.
  it("opens on the Scene that is on, so a pick shows at once", async () => {
    const { core, tell } = await open({ ...sampleWallpapers, on: "night" });
    const chosen = () => screen.getByRole("radio", { name: "Night", checked: true });
    expect(chosen()).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /^Tide/ }));
    expect(core.change).toHaveBeenCalledWith({ pick: { scene: "night", id: "night/2" } });
    // The switch stays under the pointer when it is turned off.
    fireEvent.click(screen.getByRole("switch", { name: "Scenes change the wallpaper" }));
    tell({ ...sampleWallpapers, on: "night", inScenes: false });
    expect(chosen()).toBeTruthy();
  });

  it("opens on the desktop where Scenes leave the wallpaper alone", async () => {
    await open({ ...sampleWallpapers, on: "night", inScenes: false });
    expect(screen.getByRole("radio", { name: "Desktop", checked: true })).toBeTruthy();
  });

  it("says when a pick that isn't up will be", async () => {
    await open({ ...sampleWallpapers, on: "night" });
    expect(screen.queryByText(/^You’ll see it while/)).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: "Chill" }));
    expect(screen.getByText(/^You’ll see it while Chill is on\./)).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Desktop" }));
    expect(screen.getByText(/^Night is on, so you’ll see this once it ends\./)).toBeTruthy();
  });

  it("downloads nothing by being looked at", async () => {
    const { core } = await open();
    for (const scene of screen.getAllByRole("radio", { name: /Focus|Game|Night/ }))
      fireEvent.click(scene);
    expect(core.change).not.toHaveBeenCalled();
    expect(core.chooseFolder).not.toHaveBeenCalled();
  });

  it("says how far a download is, and why one failed", async () => {
    const { tell } = await open();
    const as = (state: WallpapersView["library"][number]["wallpapers"][number]["state"]) => ({
      ...sampleWallpapers,
      library: sampleWallpapers.library.map((set) => ({
        ...set,
        wallpapers: set.wallpapers.map((one) =>
          one.id === "focus/2" ? { ...one, state } : one,
        ),
      })),
    });
    tell(as({ coming: 40 }));
    expect(screen.getByRole("button", { name: /Moss/ }).textContent).toContain("40%");
    expect(screen.getByRole("button", { name: "Moss, downloading, 40%" })).toBeTruthy();
    tell(as({ failed: "offline" }));
    expect(screen.getByRole("button", { name: "Moss, didn’t download" })).toBeTruthy();
    expect(screen.getByRole("status").textContent).toBe(
      "Moss didn’t download. GitHub can’t be reached. Pick it again to retry.",
    );
  });

  it("asks for a folder first, then uses the one it has", async () => {
    const { core, tell } = await open();
    fireEvent.click(screen.getByRole("radio", { name: "My folder" }));
    expect(core.chooseFolder).toHaveBeenCalledWith("desktop");
    expect(core.change).not.toHaveBeenCalled();
    tell({ ...sampleWallpapers, folder });
    fireEvent.click(screen.getByRole("radio", { name: "Game" }));
    fireEvent.click(screen.getByRole("radio", { name: "My folder" }));
    expect(core.change).toHaveBeenCalledWith({ folder: "game" });
  });

  it("goes back to the Scene's own from the folder", async () => {
    const { core } = await open(withFolder());
    fireEvent.click(screen.getByRole("radio", { name: "Library" }));
    expect(core.change).toHaveBeenCalledWith({
      pick: { scene: "desktop", id: "desktop/1" },
    });
  });

  it("says that the desktop has the user's own until one is picked", async () => {
    await open();
    expect(screen.getByText("Your desktop has what you chose in Windows.")).toBeTruthy();
    expect(screen.queryAllByRole("button", { pressed: true })).toEqual([]);
    expect(screen.queryByRole("switch")).toBeNull();
  });

  it("keeps the user's wallpaper out of the Scenes", async () => {
    const { core } = await open();
    fireEvent.click(screen.getByRole("radio", { name: "Night" }));
    fireEvent.click(screen.getByRole("switch", { name: "Scenes change the wallpaper" }));
    expect(core.change).toHaveBeenCalledWith({ inScenes: false });
  });

  it.each([
    ["spotlight", /only you can turn it on again/],
    ["fileGone", /isn’t on this PC any more/],
  ] as const)("asks before a Scene replaces it: %s", async (asks, why) => {
    const { core, tell } = await open();
    expect(screen.queryByText("Let Scenes change your wallpaper?")).toBeNull();
    tell({ ...sampleWallpapers, asks });
    expect(screen.getByText(why)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Keep mine" }));
    fireEvent.click(screen.getByRole("button", { name: "Let Scenes change it" }));
    expect(core.change.mock.calls).toEqual([[{ inScenes: false }], [{ inScenes: true }]]);
  });

  it("asks what the toast asks, with the same buttons", async () => {
    const rust = readFileSync("src-tauri/src/wallpapers/show.rs", "utf8");
    await open({ ...sampleWallpapers, asks: "spotlight" });
    const card = screen.getByRole("region", { name: "Let Scenes change your wallpaper?" });
    const words = [...card.querySelectorAll("h2, button")].map((one) => one.textContent);
    expect(words).toHaveLength(3);
    for (const said of words) expect(rust).toContain(`"${said}"`);
  });

  // KD-187: a wallpaper to download was called "1.8 MB Ribbon".
  it("reads a wallpaper's name first, then that it is a download and its size", async () => {
    await open();
    const named = (state: string) =>
      sampleWallpapers.library.flatMap((set) => set.wallpapers).find((one) => one.state === state);
    const away = named("away");
    const here = named("onPc");
    if (!away || !here) throw new Error("the sample has one of each");
    const mb = `${(away.bytes / 1_000_000).toFixed(1)} MB`;
    expect(screen.getAllByRole("button", { name: `${away.name}, download, ${mb}` }).length).toBeGreaterThan(0);
    expect(screen.getAllByRole("button", { name: here.name }).length).toBeGreaterThan(0);
  });

  // KD-186: the question goes with its answer, and took the focus along.
  it.each(["Keep mine", "Let Scenes change it"])("goes on past the question after %s", async (name) => {
    const { tell } = await open({ ...sampleWallpapers, asks: "spotlight" });
    const button = screen.getByRole("button", { name });
    button.focus();
    fireEvent.click(button);
    tell({ ...sampleWallpapers, asks: null });
    expect(screen.queryByRole("button", { name })).toBeNull();
    expect(document.activeElement).not.toBe(document.body);
    expect(document.activeElement?.isConnected).toBe(true);
  });

  it("lists nothing made up in a build without wallpapers", async () => {
    const none = {
      ...sampleWallpapers,
      library: [],
      scenes: sampleWallpapers.scenes.map((one) => ({ ...one, id: null, own: null })),
    };
    const { core, tell } = await open(none);
    expect(screen.queryByRole("radio", { name: "Library" })).toBeNull();
    expect(screen.getByText("No wallpapers to pick from")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Choose a folder" }));
    expect(core.chooseFolder).toHaveBeenCalledWith("desktop");
    // The desktop shows the folder; Focus can use it too.
    tell({
      ...none,
      folder,
      scenes: none.scenes.map((one) => ({ ...one, folder: one.scene === "desktop" })),
    });
    expect(screen.getByText("24 pictures.")).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Focus" }));
    expect(screen.getByText("Your own wallpaper stays up.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Use Fieldnote" }));
    expect(core.change).toHaveBeenCalledWith({ folder: "focus" });
  });

  it("sets how the folder turns", async () => {
    const { core } = await open(withFolder());
    expect(screen.getByText("dunes.jpg")).toBeTruthy();
    const every = screen.getByRole("radiogroup", { name: "Next picture" });
    fireEvent.click(within(every).getByRole("radio", { name: "1 hour" }));
    fireEvent.click(screen.getByRole("switch", { name: "Shuffle" }));
    expect(core.change.mock.calls).toEqual([
      [{ every: "hour" }],
      [{ shuffle: true }],
    ]);
  });

  it.each([
    ["reading", "Reading the folder."],
    ["gone", "This folder isn’t there now. The picture that’s up stays until it’s back."],
    [{ pictures: { count: 1, online: 0 } }, "1 picture."],
    [{ pictures: { count: 24, online: 3 } }, "24 pictures. 3 more are only in the cloud, so left out."],
    [{ pictures: { count: 0, online: 0 } }, "No JPG, PNG or BMP pictures here. The picture that’s up stays."],
  ] as const)("says how the folder is doing: %j", async (state, text) => {
    await open(withFolder({ state, picture: null }));
    expect(screen.getByRole("status").textContent).toBe(text);
    expect(screen.getByText("Fieldnote")).toBeTruthy();
  });

  it("asks for the folder's picture again when another is up", async () => {
    const { core, tell } = await open(withFolder());
    expect(core.picture.mock.calls).toEqual([[null]]);
    tell(withFolder({ picture: "reef.jpg" }));
    expect(core.picture).toHaveBeenCalledTimes(2);
    tell(withFolder({ picture: "reef.jpg" }));
    expect(core.picture).toHaveBeenCalledTimes(2);
  });
});
