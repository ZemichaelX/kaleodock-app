// What a widget says before its first reading is in ("Nothing playing",
// "Bluetooth Off", "No downloads") isn't true yet: it only means that nothing
// was read so far. So its glass stands there and its words wait for the
// first answer. The ones a widget reads with are told to `useWaits`.
import { createContext, use, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import "./firstWords.css";

/** The longest the words wait, ms: a reading that takes longer has the face say what it says without one. */
export const MOST = 1000;

type Waits = <T>(read: Promise<T>) => Promise<T>;

const asItIs: Waits = (read) => read;

const Reads = createContext<{ waits: Waits; hold: () => () => void }>({ waits: asItIs, hold: () => () => undefined });

/** Tells the face around it of a reading its words wait for; gives the same promise back. */
export function useWaits(): Waits {
  return use(Reads).waits;
}

/** In place of a face whose code is still loading: its first readings come after that. */
export function StillLoading({ children }: { children?: ReactNode }) {
  const { hold } = use(Reads);
  useLayoutEffect(() => hold(), [hold]);
  return children;
}

/** A widget's face. `on` is the selector of the glass it stands on. */
export function FirstWords({ on, children }: { on: string; children: ReactNode }) {
  const [waiting, setWaiting] = useState(true);
  // Moves with each answer, so what it brought is drawn, and has asked for
  // what it asks for in turn, before anyone looks whether that was all.
  const [answers, setAnswers] = useState(0);
  const open = useRef(0);
  const gone = useRef(false);

  const [reads] = useState(() => {
    const hold = () => {
      let held = true;
      open.current += 1;
      return () => {
        if (!held) return;
        held = false;
        open.current -= 1;
        if (!gone.current && open.current === 0) setAnswers((was) => was + 1);
      };
    };
    const waits: Waits = (read) => {
      const done = hold();
      read.then(done, done);
      return read;
    };
    return { hold, waits };
  });

  const mark = useCallback(
    (now: boolean) => {
      document.querySelector(on)?.toggleAttribute("data-unsaid", now);
    },
    [on],
  );
  // Again with each answer: a tile's own code came, and with it the tile. And
  // off again with the face, which may give way to "couldn't be shown".
  useLayoutEffect(() => {
    mark(waiting);
    return () => {
      mark(false);
    };
  }, [mark, waiting, answers]);
  // After the effects of all that is in the face, which are where it reads.
  useEffect(() => {
    if (waiting && open.current === 0) setWaiting(false);
  }, [waiting, answers]);
  useEffect(() => {
    gone.current = false;
    const timer = window.setTimeout(() => {
      setWaiting(false);
    }, MOST);
    return () => {
      gone.current = true;
      window.clearTimeout(timer);
    };
  }, []);

  return <Reads value={reads}>{children}</Reads>;
}
