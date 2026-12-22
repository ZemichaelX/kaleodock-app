// What the Settings window needs from the core. The window's own types
// live here so its pages and tests don't depend on how the core is reached
// (src/ipc/core.ts fills this in).
import type { LibraryCore } from "../library/core";
import type { LicenseLink, LicenseView } from "../ipc/bindings";

export type HideChoice = "never" | "always";
export type SizeChoice = "s" | "m" | "l";

/** Every setting the window shows, as it is saved. */
export interface SettingsView {
  /** The tone picked from what is behind the window as it opened. */
  dark: boolean;
  hide: HideChoice;
  size: SizeChoice;
  /** "Keep windows clear of the dock". */
  reserve: boolean;
  seconds: boolean;
  altTab: boolean;
  startWithWindows: boolean;
  version: string;
}

/** One setting and its new value. */
export type SettingChange =
  | { hide: HideChoice }
  | { size: SizeChoice }
  | { reserve: boolean }
  | { seconds: boolean }
  | { altTab: boolean }
  | { startWithWindows: boolean };

export interface SettingsCore {
  read: () => Promise<SettingsView | null>;
  listen: (next: (view: SettingsView) => void) => Promise<() => void>;
  change: (change: SettingChange) => void;
  /** The first frame is drawn: the window shows. */
  drawn: () => void;
  /** The title bar was pressed (`start`) or the pointer moved with it. */
  drag: (start: boolean) => void;
  /** A press while another window has the keyboard: ours takes it. */
  pressed: () => void;
  minimise: () => void;
  close: () => void;
  copyDiagnostics: () => void;
  library: LibraryCore;
  license: {
    read: () => Promise<LicenseView>;
    listen: (next: (view: LicenseView) => void) => Promise<() => void>;
    /** Opens the license window, where a key is typed. */
    enterKey: () => void;
    free: () => Promise<boolean>;
    open: (link: LicenseLink) => void;
  };
}
