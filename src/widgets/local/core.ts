import type { CitySearch } from "./spots";

/** A sound to come: once for a timer, over and over until it is stopped for an alarm. */
export interface Ring {
  /** Date.now() milliseconds. */
  at: number;
  alarm: boolean;
}

/** The PC in use from one time to another, in Date.now() milliseconds. */
export interface Stretch {
  from: number;
  to: number;
}

/** A sound after so much use of the PC (src-tauri/src/local/activity.rs). */
export interface Nudge {
  /** Minutes of use. */
  every: number;
  /** Minutes away that start it again. */
  rest: number;
  /** Seconds of the pause it asks for, after which it starts over by itself; 0 waits for the user. */
  lasts: number;
  /** The last one the user took by hand, or 0. */
  from: number;
  /** When it was snoozed, and until when. */
  snoozed: [number, number] | null;
  sound: boolean;
}

/** A screen whose brightness can be set. */
export interface ScreenLevel {
  id: number;
  builtIn: boolean;
  /** What the monitor calls itself, or empty. */
  name: string;
  /** "HDMI", or empty. */
  cable: string;
  /** 0 to 100. */
  percent: number;
}

export interface Screens {
  screens: readonly ScreenLevel[];
  /** Windows changes the brightness with the light in the room; null on a PC without a light sensor. */
  adapts: boolean | null;
}

/** Kaleo's warm tint now. */
export interface Warm {
  on: boolean;
  /** When its hours turn it off, or null without hours. */
  offAt: number | null;
}

/** How long Windows has run. */
export interface Uptime {
  since: number;
  /** An update waits for a restart. */
  restart: boolean;
  /** From Windows' event log; null when it wasn't asked for or can't be read. */
  history: { sleeps: number; on: readonly Stretch[] } | null;
}

/** A page of Windows Settings. */
export type SettingsLink = "display" | "nightLight" | "windowsUpdate";

/** What the local widgets ask of the core. Everything else they work out in the page. */
export interface LocalCore {
  /** The widgets window takes the keyboard, so a field gets the typing. */
  takeKeyboard: () => void;
  /** The app's own city list, on the PC. */
  searchCities: CitySearch;
  /** Puts `text` on the clipboard. */
  copyText: (text: string) => Promise<void>;
  /** The clipboard's text, read when the user asks for it; null if it holds none. */
  pasteText?: () => Promise<string | null>;
  /** The rings widget `id` has coming, in place of the ones it had. The core rings them, so they ring while the page sleeps. */
  setRings?: (id: number, rings: Ring[]) => Promise<void>;
  /** Stops the sound that is ringing. */
  hush?: () => Promise<void>;
  /** When the PC was in use in the last day; kept only while a widget has a nudge. */
  readUse?: () => Promise<Stretch[]>;
  /** The nudge widget `id` wants, in place of the one it had, or none. */
  setNudge?: (id: number, nudge: Nudge | null) => Promise<void>;
  /** The screens that can be dimmed, now. */
  readScreens?: () => Promise<Screens | null>;
  setScreen?: (id: number, percent: number) => void;
  /** Windows' own switch for changing the brightness with the light. */
  setScreensAdapt?: (on: boolean) => void;
  readWarm?: () => Promise<Warm | null>;
  setWarm?: (on: boolean) => void;
  /** How warm it is, 0 to 100. */
  setWarmStrength?: (percent: number) => void;
  /** The hours widget `id` wants the warm tint on over the next days, or none. The core keeps them, so they work while the page sleeps. */
  setEvening?: (id: number, hours: Stretch[] | null) => Promise<void>;
  /** `history` reads the event log too. */
  readUptime?: (history: boolean) => Promise<Uptime | null>;
  openSettings?: (link: SettingsLink) => void;
}
