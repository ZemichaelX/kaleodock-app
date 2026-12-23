import { useEffect, useRef, useState } from "react";
import type { LinkAnswer, LinkLeft, WidgetSize } from "../../ipc/bindings";
import { leftText, linkProblem } from "../agenda";
import type { LinkProblem } from "../agenda";
import type { MonthCore } from "./core";
import { Glyph } from "./Glyph";
import { Head, TextButton } from "./parts";

/** The calendar's link, to set, change or remove: Next event's form (Figma 478:30087), on the same sheet. */
export function MonthLink({
  size,
  first,
  connected,
  core,
  takeKeyboard,
  onDone,
}: {
  size: Exclude<WidgetSize, "S">;
  /** The link the user pasted, read at once. */
  first: string;
  connected: boolean;
  core: MonthCore;
  takeKeyboard: () => void;
  onDone: () => void;
}) {
  const [link, setLink] = useState(first);
  const [state, setState] = useState<"idle" | "reading" | LinkProblem>(first === "" ? "idle" : "reading");
  const problem = state === "idle" || state === "reading" ? null : linkProblem(state, size);
  const field = useRef<HTMLInputElement>(null);
  const live = useRef(false);

  useEffect(() => {
    live.current = true;
    takeKeyboard();
    field.current?.focus();
    return () => {
      live.current = false;
    };
  }, [takeKeyboard]);

  const read = (asked: string) => {
    const end = (answer: LinkAnswer) => {
      if (!live.current) return;
      if (answer === "notLoaded" || answer === "notSaved") setState(answer);
      else onDone();
    };
    void core.connect(asked).then(end, () => {
      end("notLoaded");
    });
  };
  // Once, for the link that came off the clipboard.
  const begin = useRef(first === "" ? null : read);
  useEffect(() => {
    begin.current?.(first);
    begin.current = null;
  }, [first]);

  return (
    <div className="kd-agenda" data-size={size}>
      <form
        className="kd-agenda-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (link.trim() === "" || state === "reading") return;
          setState("reading");
          read(link);
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") onDone();
        }}
      >
        <span className="kd-w-label">Secret iCal link</span>
        <label className="kd-agenda-field" data-failed={problem ? "" : undefined}>
          <Glyph name="link" />
          <input
            ref={field}
            className="kd-w-label"
            type="text"
            inputMode="url"
            aria-label="Secret iCal link"
            placeholder="Paste the link here"
            spellCheck={false}
            value={link}
            readOnly={state === "reading"}
            onChange={(event) => {
              setLink(event.target.value);
              if (problem) setState("idle");
            }}
          />
        </label>
        <span className="kd-w-caption kd-agenda-note" role="status" data-failed={problem ? "" : undefined}>
          {state === "reading" ? "Reading the calendar..." : problem}
        </span>
        <div className="kd-agenda-buttons">
          {connected ? (
            <button
              type="button"
              className="kd-wbtn kd-w-title"
              data-danger=""
              onClick={() => {
                void core.remove().then(onDone);
              }}
            >
              Remove
            </button>
          ) : null}
          <button type="button" className="kd-wbtn kd-w-title" onClick={onDone}>
            Back
          </button>
          <button type="submit" className="kd-wbtn kd-w-title" data-primary="" disabled={state === "reading"}>
            {problem ? "Try again" : "Connect"}
          </button>
        </div>
      </form>
    </div>
  );
}

/** Before there is a calendar (Figma 196:3269, State=Add calendar). */
export function AddMonth({ size, left, onPaste }: { size: Exclude<WidgetSize, "S">; left: LinkLeft | null | undefined; onPaste: () => void }) {
  const words = left
    ? leftText(left, size)
    : size === "M"
      ? "Paste the secret iCal address from your Google Calendar or Outlook settings."
      : "Google Calendar and Outlook both have a secret iCal address in their settings. It stays on this PC.";
  return (
    <div className="kd-agenda" data-size={size}>
      <Head icon="calendar" title="Month" />
      <div className="kd-agenda-empty">
        {size === "L" ? (
          <>
            <span className="kd-agenda-well">
              <Glyph name="calendar" size={20} />
            </span>
            {left === "unread" ? null : <span className="kd-w-title">Add your calendar</span>}
          </>
        ) : null}
        <span role={left ? "status" : undefined} className={size === "L" ? "kd-w-body kd-agenda-quiet" : "kd-w-label kd-agenda-wrap"}>
          {words}
        </span>
      </div>
      {/* That run can't keep a link either. */}
      {left === "unread" ? null : (
        <span className="kl-foot">
          <TextButton icon="link" primary onClick={onPaste}>
            Paste calendar link
          </TextButton>
        </span>
      )}
    </div>
  );
}
