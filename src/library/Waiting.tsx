import { useEffect, useRef, useState } from "react";
import type {
  PlaceWaiting,
  WaitingWidget,
  WidgetKind,
  WidgetSize,
} from "../ipc/bindings";
import { Button, Row, Rows } from "../settings/controls";
import type { LibraryCore, LibraryView } from "./core";
import { LiveState } from "./live";

/** What the last try came to, and the size it was for. */
interface Tried {
  size: WidgetSize;
  answer: PlaceWaiting;
}

/** The one smaller size on offer: the largest that fits. */
const offered = (tried: Tried | undefined) =>
  tried?.answer.kind === "noRoom" ? tried.answer.smaller[0] : undefined;

function rowText({ size }: WaitingWidget, tried: Tried | undefined): string {
  if (!tried || tried.answer.kind === "placed") return `Size ${size}`;
  if (tried.answer.kind === "refused") return "It wasn’t placed. Try again.";
  const smaller = offered(tried);
  return smaller
    ? `No room at ${tried.size} yet. ${smaller} fits now.`
    : `No room at ${tried.size} yet.`;
}

/** Stops the alarm that rings, and goes with it: `onGone` takes the keyboard on. */
function Stop({
  name,
  onStop,
  onGone,
}: {
  name: string;
  onStop: () => void;
  onGone: () => void;
}) {
  const pressed = useRef(false);
  const gone = useRef(onGone);
  useEffect(() => {
    gone.current = onGone;
  });
  useEffect(
    () => () => {
      if (pressed.current && document.activeElement === document.body) {
        gone.current();
      }
    },
    [],
  );
  return (
    <Button
      label={`Stop ${name}`}
      onClick={() => {
        pressed.current = true;
        onStop();
      }}
    >
      Stop
    </Button>
  );
}

/**
 * The widgets no spot on the desktop is free for. Each comes out by itself
 * when there is room, or here, at a smaller size if the user picks it. What
 * one goes on doing meanwhile is said beside its name.
 */
export function Waiting({
  view,
  only,
  show = null,
  core: { place, remove, doing },
  onShown,
  onEmptied,
}: {
  view: LibraryView;
  /** Only this kind's, on its own page. */
  only?: WidgetKind;
  /** The one the library was opened at: its Place button gets the focus. */
  show?: number | null;
  core: Pick<LibraryCore, "place" | "remove" | "doing">;
  onShown?: () => void;
  /** The last one was placed or removed from here: the keyboard needs a new place. */
  onEmptied: () => void;
}) {
  const waiting = view.out.waiting.filter(({ kind }) => !only || kind === only);
  const [tries, setTries] = useState<Readonly<Record<number, Tried>>>({});
  const list = useRef<HTMLElement>(null);
  // Where in the list the user pressed a button, until its row goes.
  const pressed = useRef<{ id: number; at: number } | null>(null);
  const focusRow = (at: number) => {
    const row = list.current?.querySelectorAll(".kd-set-row")[at];
    row?.querySelector("button")?.focus();
  };
  useEffect(() => {
    if (show === null) return;
    // One that came out meanwhile isn't there any more.
    focusRow(waiting.findIndex(({ id }) => id === show));
    onShown?.();
  }, [show, waiting, onShown]);
  useEffect(() => {
    const from = pressed.current;
    if (!from || waiting.some(({ id }) => id === from.id)) return;
    pressed.current = null;
    // Only when its row took the focus with it.
    if (document.activeElement !== document.body) return;
    if (waiting.length > 0) focusRow(Math.min(from.at, waiting.length - 1));
    else onEmptied();
  }, [waiting, onEmptied]);
  if (waiting.length === 0) return null;

  const ask = (id: number, at: number, size: WidgetSize) => {
    pressed.current = { id, at };
    void place(id, size).then((answer) => {
      setTries((before) => ({ ...before, [id]: { size, answer } }));
    });
  };
  return (
    <section
      ref={list}
      className="kd-lib-section"
      aria-label="Waiting for space"
    >
      <div className="kd-lib-waiting">
        <h2 className="kd-set-row-title">Waiting for space</h2>
        <p className="kd-set-caption">
          Move or remove a widget on the desktop to make room.
        </p>
      </div>
      <Rows>
        {waiting.map((item, at) => {
          const { id, kind, size } = item;
          const name = view.widgets.find((one) => one.kind === kind)?.name ?? kind;
          const smaller = offered(tries[id]);
          return (
            <LiveState
              key={id}
              id={id}
              kind={kind}
              calendar={view.out.calendar}
              doing={doing}
            >
              {({ text: does, rings }) => (
                <Row
                  title={does ? `${name}: ${does}` : name}
                  text={rowText(item, tries[id])}
                  live
                  control={({ describedby }) => (
                    <div className="kd-lib-place">
                      {rings && (
                        <Stop
                          name={name}
                          onStop={() => {
                            void doing.alarm?.stop(id);
                          }}
                          onGone={() => {
                            focusRow(at);
                          }}
                        />
                      )}
                      <Button
                        label={`Place ${name}`}
                        describedby={describedby}
                        onClick={() => {
                          ask(id, at, size);
                        }}
                      >
                        Place
                      </Button>
                      {smaller && (
                        <Button
                          label={`Place at ${smaller}: ${name}`}
                          describedby={describedby}
                          onClick={() => {
                            ask(id, at, smaller);
                          }}
                        >
                          Place at {smaller}
                        </Button>
                      )}
                      <Button
                        label={`Remove ${name}`}
                        onClick={() => {
                          pressed.current = { id, at };
                          remove(id);
                        }}
                      >
                        Remove
                      </Button>
                    </div>
                  )}
                />
              )}
            </LiveState>
          );
        })}
      </Rows>
    </section>
  );
}
