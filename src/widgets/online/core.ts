import { useCallback, useEffect, useState } from "react";
import { useCoreValue } from "../../ipc/useCoreValue";

/** The online widgets' door to the core (src-tauri/src/online). */
export interface OnlineCore {
  /** Answers one question; both are JSON, "null" when it isn't known. */
  ask: (ask: string) => Promise<string>;
  /** Hears the name of a service whose account moved on. */
  listen: (listener: (service: string) => void) => Promise<() => void>;
  /** The widgets window takes the keyboard, so a field gets the typing. */
  takeKeyboard: () => void;
}

// The shapes below are the core's (crates/core/src/online/serve.rs).

/** A service the user signs in to. */
export type Service = "github";

/** Why connecting didn't finish; `notSetUp` is a build without the app's ID. */
export type Failure = "denied" | "expired" | "offline" | "refused" | "notSetUp";

export type Account =
  | { state: "out"; failure: Failure | null }
  | { state: "asking" }
  | { state: "code"; code: string; page: string; untilMs: number }
  | { state: "in" }
  | { state: "ended" };

export type Health = "waiting" | "good" | "offline" | "limited" | "refused" | "signedOut";

export interface Reading<T> {
  /** The last one that came through, however old. */
  value: T | null;
  /** ms since 1970; 0 never. */
  updatedMs: number;
  health: Health;
  /** Asking again before this gives the same. */
  nextMs: number;
}

/** What a widget can ask, and the answer to each. */
export interface Asks {
  account: { ask: { service: Service }; answer: Account };
  connect: { ask: { service: Service }; answer: Account };
  leave: { ask: { service: Service }; answer: Account };
  openCode: { ask: { service: Service }; answer: null };
  open: { ask: { url: string }; answer: null };
  backOnline: { ask: object; answer: null };
}

/** One question to the core. */
export async function ask<W extends keyof Asks>(
  core: OnlineCore,
  what: W,
  rest: Asks[W]["ask"],
): Promise<Asks[W]["answer"] | null> {
  return JSON.parse(await core.ask(JSON.stringify({ what, ...rest }))) as Asks[W]["answer"] | null;
}

/** Opens a page in the user's browser. */
export function open(core: OnlineCore, url: string): void {
  void ask(core, "open", { url });
}

/** Where the service's account stands, kept up to date; null until the first answer. */
export function useAccount(core: OnlineCore, service: Service): Account | null {
  const read = useCallback(() => ask(core, "account", { service }), [core, service]);
  const listen = useCallback(
    (listener: (account: Account | null) => void) =>
      core.listen((changed) => {
        if (changed === service) void read().then(listener);
      }),
    [core, service, read],
  );
  return useCoreValue(read, listen);
}

/** The core says when to ask again; never sooner than this, or later than that. */
const SOONEST = 5_000;
const LATEST = 60 * 60_000;

/**
 * A reading from the core, asked for again when the core says it is due
 * and only while the page can be seen. `question` is null while there is
 * nothing to ask (not signed in, say). Widgets that ask the same share one
 * request in the core.
 */
export function useOnline<T>(core: OnlineCore, question: { what: string } | null): Reading<T> | null {
  const text = question ? JSON.stringify(question) : null;
  const [got, setGot] = useState<{ text: string; reading: Reading<T> } | null>(null);
  useEffect(() => {
    if (text === null) return undefined;
    let live = true;
    let busy = false;
    let timer: number | undefined;
    const go = () => {
      window.clearTimeout(timer);
      if (busy || !live || document.visibilityState !== "visible") return;
      busy = true;
      void core
        .ask(text)
        .then((answer) => JSON.parse(answer) as Reading<T> | null)
        .catch(() => null)
        .then((reading) => {
          busy = false;
          if (!live) return;
          if (reading) setGot({ text, reading });
          const wait = (reading?.nextMs ?? 0) - Date.now();
          timer = window.setTimeout(go, Math.min(LATEST, Math.max(SOONEST, wait)));
        });
    };
    // Windows is back on the network: no need to sit out the wait.
    const online = () => {
      void ask(core, "backOnline", {}).then(go);
    };
    go();
    document.addEventListener("visibilitychange", go);
    window.addEventListener("online", online);
    return () => {
      live = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", go);
      window.removeEventListener("online", online);
    };
  }, [core, text]);
  return got?.text === text ? got.reading : null;
}
