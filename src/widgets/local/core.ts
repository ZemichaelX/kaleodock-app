import type { CitySearch } from "./spots";

/** A sound to come: once for a timer, over and over until it is stopped for an alarm. */
export interface Ring {
  /** Date.now() milliseconds. */
  at: number;
  alarm: boolean;
}

/** What the local widgets ask of the core. Everything else they work out in the page. */
export interface LocalCore {
  /** The widgets window takes the keyboard, so a field gets the typing. */
  takeKeyboard: () => void;
  /** The app's own city list, on the PC. */
  searchCities: CitySearch;
  /** Puts `text` on the clipboard. */
  copyText: (text: string) => Promise<void>;
  /** The rings widget `id` has coming, in place of the ones it had. The core rings them, so they ring while the page sleeps. */
  setRings?: (id: number, rings: Ring[]) => Promise<void>;
  /** Stops the sound that is ringing. */
  hush?: () => Promise<void>;
}
