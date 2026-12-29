// What the Wallpapers page needs from the core (src/ipc/core.ts fills this
// in).
import type {
  WallpaperChange,
  WallpaperScene,
  WallpapersView_Serialize,
} from "../ipc/bindings";

export type WallpapersView = WallpapersView_Serialize;

export interface WallpapersCore {
  read: () => Promise<WallpapersView | null>;
  listen: (next: (view: WallpapersView) => void) => Promise<() => void>;
  change: (change: WallpaperChange) => void;
  /** Opens Windows' own dialog; the Scene shows the folder that is chosen. */
  chooseFolder: (scene: WallpaperScene) => void;
  /**
   * A small picture of one of the library's, or with null of the one that is
   * up in the user's folder.
   */
  picture: (id: string | null) => Promise<string | null>;
}
