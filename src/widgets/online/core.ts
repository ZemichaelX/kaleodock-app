/** The online widgets' door to the core (src-tauri/src/online.rs). */
export interface OnlineCore {
  /** Answers one question; both are JSON, "null" when it isn't known. */
  ask: (ask: string) => Promise<string>;
  /** Hears the name of a service whose account moved on. */
  listen: (listener: (service: string) => void) => Promise<() => void>;
  /** The widgets window takes the keyboard, so a field gets the typing. */
  takeKeyboard: () => void;
}
