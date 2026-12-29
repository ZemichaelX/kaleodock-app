// Made-up wallpapers for tests and test pages.
import type { WallpaperScene } from "../ipc/bindings";
import type { WallpapersView } from "./core";

const SETS: readonly [string, string, readonly string[]][] = [
  ["desktop", "Desktop", ["Four petals", "Harbour"]],
  ["abstract", "Abstract", ["Folds", "Ribbon"]],
  ["focus", "Focus", ["Sage", "Moss", "Paper hills", "Quiet morning over the lake"]],
  ["game", "Game", ["Ember"]],
  ["stream", "Stream", ["Signal"]],
  ["chill", "Chill", ["Peach"]],
  ["night", "Night", ["Lantern", "Tide"]],
  ["code", "Code", ["Slate"]],
  ["create", "Create", ["Bloom"]],
];

const SCENES: readonly WallpaperScene[] = [
  "desktop",
  "focus",
  "game",
  "stream",
  "chill",
  "night",
  "code",
  "create",
];

export const sampleWallpapers: WallpapersView = {
  library: SETS.map(([set, title, names]) => ({
    id: set,
    name: title,
    wallpapers: names.map((name, at) => ({
      id: `${set}/${String(at + 1)}`,
      name,
      bytes: 1_840_000,
      state: at === 0 && set !== "abstract" ? ("onPc" as const) : ("away" as const),
    })),
  })),
  scenes: SCENES.map((scene) => ({
    scene,
    id: scene === "desktop" ? null : `${scene}/1`,
    folder: false,
    own: `${scene}/1`,
    waitsFor: null,
  })),
  on: "desktop",
  folder: null,
  every: "day",
  shuffle: false,
  inScenes: true,
  asks: null,
  refused: false,
};
