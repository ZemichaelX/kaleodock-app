// What the Settings window needs from the core. The window's own types
// live here so its pages and tests don't depend on how the core is reached
// (src/ipc/core.ts fills this in).
import type { NextEventRowCore } from "../island/NextEventRow";
import type { LibraryCore } from "../library/core";
import type { CalendarRowCore } from "../widgets/online/CalendarRow";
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
  checkForUpdates: boolean;
  version: string;
}

/** One setting and its new value. */
export type SettingChange =
  | { hide: HideChoice }
  | { size: SizeChoice }
  | { reserve: boolean }
  | { seconds: boolean }
  | { altTab: boolean }
  | { startWithWindows: boolean }
  | { checkForUpdates: boolean };

/** Where updates stand (src-tauri/src/update.rs has what each phase means). */
export interface UpdateView {
  phase:
    | "off"
    | "waiting"
    | "looking"
    | "latest"
    | "ready"
    | "unreachable"
    | "refused";
  /** The version that is ready to install. */
  version: string | null;
  /** The last version that was tried and isn't there. */
  failed: { version: string; installed: boolean } | null;
}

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
  /** The calendar link, which every part that shows events reads. */
  calendar: CalendarRowCore;
  /** "Next event on the Island". */
  nextEvent: NextEventRowCore;
  update: {
    read: () => Promise<UpdateView>;
    listen: (next: (view: UpdateView) => void) => Promise<() => void>;
    check: () => void;
    /** Quits the dock, installs what is ready and starts it again. */
    restart: () => void;
  };
  license: {
    read: () => Promise<LicenseView>;
    listen: (next: (view: LicenseView) => void) => Promise<() => void>;
    /** Opens the license window, where a key is typed. */
    enterKey: () => void;
    free: () => Promise<boolean>;
    open: (link: LicenseLink) => void;
  };
}
