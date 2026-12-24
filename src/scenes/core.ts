// What the pages need to know of Scenes. The types live here so the pages
// and tests don't depend on how the core is reached (src/ipc/core.ts fills
// this in).
import type { SceneApp, SceneName, SceneWhen } from "../ipc/bindings";

export type { SceneApp, SceneName, SceneWhen };

export interface SceneInfo {
  id: SceneName;
  /** It turns Do Not Disturb on. */
  quiet: boolean;
  /** When it turns on by itself; null for never. */
  when: SceneWhen | null;
  /** The widgets it starts with, by name: not those this build holds back. */
  starts: readonly string[];
}

export interface ScenesView {
  /** The Scene that is on; null for the Desktop. */
  on: SceneName | null;
  /** It turned on by itself, and goes again by itself. */
  byItself: boolean;
  /** Game turns on by itself with a full-screen game. */
  games: boolean;
  /** In the order of their keys, Alt+1 to Alt+7. */
  scenes: readonly SceneInfo[];
  /** Alt+1 to Alt+7 and Alt+0 switch. */
  keys: boolean;
  /** The numbers whose key another app has. */
  taken: readonly number[];
  /** The last switch couldn't be saved, so what was on stayed on: why, for the user. */
  unsaved?: string | null;
}

export interface ScenesSource {
  read: () => Promise<ScenesView>;
  listen: (next: (view: ScenesView) => void) => Promise<() => void>;
}

export interface ScenesCore extends ScenesSource {
  /** Switches to a Scene, or back to the Desktop for null. */
  turnOn: (scene: SceneName | null) => void;
  setQuiet: (scene: SceneName, on: boolean) => void;
  setKeys: (on: boolean) => void;
  setWhen: (scene: SceneName, when: SceneWhen | null) => void;
  setGames: (on: boolean) => void;
  /** The apps in the dock now, by name. */
  apps: () => Promise<readonly SceneApp[]>;
}

export const DESKTOP = "Desktop";

/** Each Scene's name. */
export const SCENES: Record<SceneName, { name: string }> = {
  focus: { name: "Focus" },
  game: { name: "Game" },
  stream: { name: "Stream" },
  chill: { name: "Chill" },
  night: { name: "Night" },
  code: { name: "Code" },
  create: { name: "Create" },
};

/** What a Scene starts with, in words: "CPU, Clock and Weather". */
export function startsText({ starts }: SceneInfo): string {
  const last = starts.at(-1) ?? "";
  return starts.length > 1 ? `${starts.slice(0, -1).join(", ")} and ${last}` : last;
}

/** The number Alt switches to `scene` with. */
export function numberOf(view: ScenesView, scene: SceneName | null): number {
  return scene === null ? 0 : view.scenes.findIndex(({ id }) => id === scene) + 1;
}

/** The Scene that is on, for the Island's tile: "Focus", "Alt + 1". */
export function sceneTile(view: ScenesView): { name: string; keys: string } {
  return {
    name: view.on === null ? DESKTOP : SCENES[view.on].name,
    keys: view.keys ? `Alt + ${String(numberOf(view, view.on))}` : "keys off",
  };
}
