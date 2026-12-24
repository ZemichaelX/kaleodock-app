import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OpenApp } from "./OpenAppButton";
import type { AppsCore } from "./openApp";
import { findApp } from "./openApp";

const app = (id: string, name: string) => ({ id, name, pinned: false });
const player = app("aumid:microsoft.zunemusic_8wekyb3d8bbwe!microsoft.zunemusic", "Media Player");
const spotify = app("aumid:spotifyab.spotifymusic_zpdnekdrzrea0!spotify", "Spotify");
const steam = app("aumid:valve.steam.client", "Steam");

const with_ = (...apps: ReturnType<typeof app>[]) => ({ list: vi.fn(() => Promise.resolve(apps)), open: vi.fn() }) satisfies AppsCore;

describe("the app a card opens", () => {
  it("is the one the user is likely to want, and Windows' own without it", async () => {
    expect(await findApp(with_(player, spotify), "music")).toBe(spotify.id);
    expect(await findApp(with_(player), "music")).toBe(player.id);
  });

  it("is not one whose name only starts alike", async () => {
    expect(await findApp(with_(app("aumid:x", "SteamVR settings"), app("aumid:y", "Steamworks help")), "steam")).toBeNull();
    expect(await findApp(with_(app("aumid:y", "Steamworks help"), steam), "steam")).toBe(steam.id);
  });

  it("is none when Windows gives no list", async () => {
    expect(await findApp({ list: () => Promise.reject(new Error("no")), open: vi.fn() }, "music")).toBeNull();
  });
});

describe("its button", () => {
  const press = async () => {
    await act(async () => {
      fireEvent.click(screen.getByRole("button"));
      await Promise.resolve();
    });
  };

  it("asks for the list at the press and not before, and opens the app", async () => {
    const core = with_(player);
    render(<OpenApp core={core} wanted="music" />);
    expect(core.list).not.toHaveBeenCalled();
    await press();
    await vi.waitFor(() => {
      expect(core.open).toHaveBeenCalledWith(player.id);
    });
  });

  it("says so in its place when the app isn't there", async () => {
    const core = with_(player);
    render(<OpenApp core={core} wanted="docker" />);
    await press();
    expect((await screen.findByRole("status")).textContent).toBe("Docker isn’t on this PC.");
    expect(core.open).not.toHaveBeenCalled();
  });
});
