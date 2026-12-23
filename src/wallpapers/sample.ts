// Made-up wallpapers for tests and test pages.
import type { WallpaperScene, WallpaperSet } from "../ipc/bindings";
import type { WallpapersView } from "./core";

const SETS: readonly [WallpaperSet, readonly string[]][] = [
  ["desktop", ["Four petals", "Harbour"]],
  ["focus", ["Sage", "Moss", "Paper hills", "Quiet morning over the lake"]],
  ["game", ["Ember"]],
  ["stream", ["Signal"]],
  ["chill", ["Peach"]],
  ["night", ["Lantern", "Tide"]],
  ["code", ["Slate"]],
  ["create", ["Bloom"]],
  ["abstract", ["Folds", "Ribbon"]],
];

export const sampleWallpapers: WallpapersView = {
  library: SETS.flatMap(([set, names]) =>
    names.map((name, at) => ({
      id: `${set}-${String(at + 1)}`,
      name,
      set,
      bytes: 4_210_000,
      state: at === 0 && set !== "abstract" ? ("onPc" as const) : ("away" as const),
    })),
  ),
  scenes: SETS.slice(0, 8).map(([scene]) => ({
    scene: scene as WallpaperScene,
    id: `${scene}-1`,
    waitsFor: null,
  })),
  folder: null,
  every: "day",
  shuffle: false,
};
