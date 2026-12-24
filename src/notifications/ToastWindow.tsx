import { useCallback, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { lookAttributes } from "../design/look";
import type { Part } from "../island/shape";
import { useLook, type LookCore } from "./look";
import { boxParts, usePointerRelay, type PointerInput } from "./pointer";
import { Toast } from "./Toast";
import type { Note } from "./types";
import "./notifications.css";

// The toast's window (src-tauri/src/notifications.rs): at the dock's end,
// warm and hidden until a toast shows. The window is larger than the
// toast (its shadow needs room) and never takes the pointer: the core's
// sensor takes it on the toast's own box, which this page gives it, and
// tells the page what the pointer did there. So a click beside the toast
// reaches what is under it, and the toast never takes the keyboard from
// the app the user is in, unless they send it there themselves (the core
// gives this window the keyboard, and Esc gives it back).

/** The toast's corner (notifications.css keeps the same number). */
const RADIUS = 20;
/** A toast that goes fades out this long (notifications.css keeps the same number). */
export const LEAVE_MS = 150;

export interface ToastCore extends LookCore {
  /** The toast that shows now, if any: for a page that loads meanwhile. */
  read: () => Promise<Note | null>;
  /** The toast to show, or none. */
  listen: (next: (note: Note | null) => void) => Promise<() => void>;
  act: (noteId: number, actionId: string) => Promise<void>;
  dismiss: (noteId: number) => Promise<void>;
  done: (noteId: number) => Promise<void>;
  /** Where the pointer may be taken (CSS px in the window): the toast's box, or nothing. */
  surface: (parts: Part[], resting: boolean) => Promise<void>;
  /** What the pointer did there. */
  onInput: (listener: (input: PointerInput) => void) => Promise<() => void>;
  /** Esc, while this window has the keyboard: it goes back to the app that had it. */
  leave: () => Promise<void>;
}

export function ToastWindow({ core }: { core: ToastCore }) {
  const [note, setNote] = useState<Note | null>(null);
  // The one that is fading out, drawn under nothing for a moment.
  const [leaving, setLeaving] = useState<Note | null>(null);
  const shown = useRef<Note | null>(null);
  useEffect(() => {
    let live = true;
    let stop: (() => void) | null = null;
    const show = (next: Note | null) => {
      if (!live) return;
      const was = shown.current;
      shown.current = next;
      setNote(next);
      if (was && !next) setLeaving(was);
      else setLeaving(null);
    };
    void core
      .read()
      .then(show)
      .catch(() => undefined);
    void core.listen(show).then((unlisten) => {
      if (live) stop = unlisten;
      else unlisten();
    });
    return () => {
      live = false;
      stop?.();
    };
  }, [core]);
  useEffect(() => {
    if (!leaving) return undefined;
    const timer = window.setTimeout(() => {
      setLeaving(null);
    }, LEAVE_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [leaving]);

  // The toast's box, told to the core each time it changes: it is where
  // the pointer may be taken. A toast that goes gives it up at once, and
  // says it is still drawn until it has faded out: the window stays that
  // long.
  const box = useRef<HTMLDivElement>(null);
  // Nothing said yet: the first word always goes, even if it is "nothing".
  const said = useRef<string | null>(null);
  const report = useCallback(() => {
    const rect = note ? box.current?.getBoundingClientRect() : undefined;
    const parts = rect && rect.width > 0 ? boxParts(rect, RADIUS) : [];
    const resting = leaving === null;
    // The core counts in the screen's pixels: the same box is another one
    // to it after the scale or Windows' text size changed.
    const key = `${String(resting)}:${String(window.devicePixelRatio)}:${parts
      .map((part) => `${String(part.x)},${String(part.y)},${String(part.width)},${String(part.height)}`)
      .join(";")}`;
    if (key === said.current) return;
    said.current = key;
    void core.surface(parts, resting).catch(() => undefined);
  }, [core, note, leaving]);
  useLayoutEffect(() => {
    report();
    const element = box.current;
    if (!element || typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(report);
    observer.observe(element);
    window.addEventListener("resize", report);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", report);
    };
  }, [report]);

  const held = usePointerRelay(core.onInput);

  // The keyboard, when the user sends it here: the first button has it,
  // Tab moves between them, Esc sends it back.
  useEffect(() => {
    const arrived = () => {
      box.current?.querySelector<HTMLButtonElement>("button")?.focus({ preventScroll: true });
    };
    window.addEventListener("focus", arrived);
    return () => {
      window.removeEventListener("focus", arrived);
    };
  }, []);
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    void core.leave().catch(() => undefined);
  };

  const actions = {
    act: (id: number, action: string) => {
      void core.act(id, action).catch(() => undefined);
    },
    dismiss: (id: number) => {
      void core.dismiss(id).catch(() => undefined);
    },
    done: (id: number) => {
      void core.done(id).catch(() => undefined);
    },
  };
  // The toast's tone is its own: from what is behind it on screen (a
  // light window, say), not the dock's, which comes from the wallpaper.
  const look = useLook(core);
  const drawn = note ?? leaving;
  return (
    <div className="note-toast-stage" onKeyDown={onKeyDown} {...(look ? lookAttributes(look) : {})}>
      {drawn ? (
        <div className="note-toast-place" data-leaving={note === null} key={drawn.id} ref={note ? box : null}>
          <Toast note={drawn} actions={actions} held={held} />
        </div>
      ) : null}
    </div>
  );
}
