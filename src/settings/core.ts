// What the Settings window needs from the core. The window's own types
// live here so its pages and tests don't depend on how the core is reached
// (src/ipc/core.ts fills this in).
import type { NextEventRowCore } from "../island/NextEventRow";
import type { LibraryCore } from "../library/core";
import type { ScenesCore } from "../scenes/core";
import type { WallpapersCore } from "../wallpapers/core";
import type { CalendarRowCore } from "../widgets/online/CalendarRow";
import type { FreeOutcome, LicenseLink, LicenseView } from "../ipc/bindings";

export type HideChoice = "never" | "always" | "inTheWay";
/** Whether the Island lies over windows: it steps aside, stays, or never shows. */
export type IslandChoice = "automatic" | "always" | "off";
/** The screen edge the dock is on. */
export type EdgeChoice = "bottom" | "top" | "left" | "right";
export type SizeChoice = "s" | "m" | "l";
/** How round the bar's corners are. */
export type CornersChoice = NamedCorners | { custom: number };
export type NamedCorners = "slight" | "rounded" | "pill";
/**
 * The slider that "Custom" opens. Everything but `depth` in thousandths of
 * it: its two ends, where the named choices are, and where it stands.
 */
export interface CornerSlider {
  /** The bar's depth, in DIP. */
  depth: number;
  least: number;
  slight: number;
  rounded: number;
  pill: number;
  now: number;
}
export type GlassChoice = "clear" | "prism" | "frost" | "solid";
/** "windows" is Match Windows. */
export type ToneChoice = "auto" | "light" | "dark" | "windows";

/** Every setting the window shows, as it is saved. */
export interface SettingsView {
  /** The tone the user asked for, or the one picked from what is behind the window as it opened. */
  dark: boolean;
  hide: HideChoice;
  /** "Island". */
  island: IslandChoice;
  /** "Position". */
  edge: EdgeChoice;
  size: SizeChoice;
  /** "Corners". */
  corners: CornersChoice;
  /** What "Custom" opens, for the size the dock has. */
  cornerSlider: CornerSlider;
  /** "Keep windows clear of the dock". */
  reserve: boolean;
  seconds: boolean;
  /** Windows' regional format, and whether its clock is a 12 hour one. */
  locale: string;
  hour12: boolean;
  altTab: boolean;
  startWithWindows: boolean;
  checkForUpdates: boolean;
  glass: GlassChoice;
  tone: ToneChoice;
  /** Windows' transparency effects are on. Off, every glass is solid. */
  transparency: boolean;
  /** Energy saver is on, and every glass is solid until it goes off. */
  energySaver: boolean;
  version: string;
  /** The commit this build is of; empty in a release. */
  commit: string;
}

/** One setting and its new value. */
export type SettingChange =
  | { hide: HideChoice }
  | { island: IslandChoice }
  | { edge: EdgeChoice }
  | { size: SizeChoice }
  | { corners: CornersChoice }
  /** The slider is being dragged: the dock shows it and nothing is saved. */
  | { tryCorners: number }
  | { reserve: boolean }
  | { seconds: boolean }
  | { altTab: boolean }
  | { startWithWindows: boolean }
  | { checkForUpdates: boolean }
  | { glass: GlassChoice }
  | { tone: ToneChoice };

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
  /** Why it was refused, when that is known. */
  refusal: { kind: "noRoom"; mb: number } | { kind: "held" } | null;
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
  /** As in the dock's menu: the taskbar comes back. */
  quit: () => void;
  /** Opens an email to support with the versions in it. Sends nothing.
   * Says whether a mail app answered. */
  writeFeedback: () => Promise<boolean>;
  /** Puts support's address on the clipboard. */
  copyAddress: () => void;
  /** The calendar link, which every part that shows events reads. */
  calendar: CalendarRowCore;
  /** "Next event on the Island". */
  nextEvent: NextEventRowCore;
  library: LibraryCore;
  scenes: ScenesCore;
  wallpapers: WallpapersCore;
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
    free: () => Promise<FreeOutcome>;
    open: (link: LicenseLink) => void;
  };
}
