import type { ReactNode } from "react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import type { AgendaView, CalendarView, WidgetSize } from "../ipc/bindings";
import { useCoreValue } from "../ipc/useCoreValue";
import type { AgendaEvent, Words } from "./agenda";
import {
  dayWord,
  eventsOf,
  freeAfter,
  laterEvents,
  nextEvent,
  span,
  untilWord,
  wordsFor,
} from "./agenda";

/** What the Next event widget asks of the core. */
export interface AgendaCore {
  read: () => Promise<AgendaView | null>;
  listen: (listener: (view: AgendaView | null) => void) => Promise<() => void>;
  /** Reads the calendar at the link and keeps it; null when it didn't load. */
  connect: (link: string) => Promise<AgendaView | null>;
  /** The link on the clipboard, if it holds one. */
  paste: () => Promise<string | null>;
  remove: () => Promise<void>;
  /** The widgets window takes the keyboard, so the link field gets the typing. */
  takeKeyboard: () => void;
}

interface NextEventWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: AgendaCore;
  /** For tests and the design shots: a fixed calendar and time. */
  agenda?: AgendaView;
  now?: number;
}

/** The time now, again at each minute while the widgets can be seen. */
export function useMinute(fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    let timer: number | undefined;
    const go = () => {
      window.clearTimeout(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      const at = Date.now();
      setNow(at);
      timer = window.setTimeout(go, 60_000 - (at % 60_000));
    };
    go();
    document.addEventListener("visibilitychange", go);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", go);
    };
  }, [fixed]);
  return fixed ?? now;
}

const FAILED =
  "That link did not load. Check that it ends in .ics and is the secret address, not the public one.";

/**
 * The link form (Figma 478:30087, "Other"): the link field, Back and
 * Connect, "Reading the calendar..." while it loads and the reason when it
 * doesn't. Remove shows when a calendar is set.
 */
export function LinkForm({
  core,
  size,
  first,
  connected,
  onDone,
}: {
  core: AgendaCore;
  size: WidgetSize;
  first: string;
  connected: boolean;
  onDone: () => void;
}) {
  const [link, setLink] = useState(first);
  const [state, setState] = useState<"idle" | "reading" | "failed">(
    first === "" ? "idle" : "reading",
  );
  const field = useRef<HTMLInputElement>(null);
  const mounted = useRef(false);

  useEffect(() => {
    mounted.current = true;
    core.takeKeyboard();
    field.current?.focus();
    return () => {
      mounted.current = false;
    };
  }, [core]);

  // A link that came off the clipboard is read at once.
  useEffect(() => {
    if (first === "") return undefined;
    let live = true;
    void core.connect(first).then((view) => {
      if (!live) return;
      if (view) onDone();
      else setState("failed");
    });
    return () => {
      live = false;
    };
  }, [core, first, onDone]);

  const connect = (asked: string) => {
    setState("reading");
    void core.connect(asked).then((view) => {
      if (!mounted.current) return;
      if (view) onDone();
      else setState("failed");
    });
  };

  return (
    <form
      className="kd-agenda-form"
      data-size={size}
      onSubmit={(event) => {
        event.preventDefault();
        if (link.trim() !== "") connect(link);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onDone();
      }}
    >
      {size !== "S" && <span className="kd-w-label">Secret iCal link</span>}
      <label
        className="kd-agenda-field"
        data-failed={state === "failed" ? "" : undefined}
      >
        <Icon name="link" size={16} />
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
            if (state === "failed") setState("idle");
          }}
        />
      </label>
      <span
        className="kd-w-caption kd-agenda-note"
        role="status"
        data-failed={state === "failed" ? "" : undefined}
      >
        {state === "reading"
          ? "Reading the calendar..."
          : state === "failed"
            ? FAILED
            : ""}
      </span>
      <div className="kd-agenda-buttons">
        {connected && size !== "S" && (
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
        )}
        <button type="button" className="kd-wbtn kd-w-title" onClick={onDone}>
          Back
        </button>
        <button
          type="submit"
          className="kd-wbtn kd-w-title"
          data-primary=""
          disabled={state === "reading"}
        >
          {state === "failed" ? "Try again" : "Connect"}
        </button>
      </div>
    </form>
  );
}

/** A calendar widget's empty state (Next event: Figma 1066:60406, 60435, 60471). */
export function AddCalendar({
  size,
  icon,
  head,
  onPaste,
}: {
  size: WidgetSize;
  icon: IconName;
  head: string;
  onPaste: () => void;
}) {
  const body =
    size === "S"
      ? "Paste your secret iCal link from Google or Outlook."
      : size === "M"
        ? "Paste the secret iCal address from your Google Calendar or Outlook settings."
        : "Google Calendar and Outlook both have a secret iCal address in their settings. It stays on this PC.";
  return (
    <>
      <div className="kd-agenda-head">
        <Icon name={icon} size={16} />
        <span className="kd-w-label">{head}</span>
      </div>
      <div className="kd-agenda-empty">
        {size === "L" && (
          <>
            <span className="kd-agenda-well">
              <Icon name={icon} size={20} />
            </span>
            <span className="kd-w-title">Add your calendar</span>
          </>
        )}
        <span
          className={
            size === "L"
              ? "kd-w-body kd-agenda-quiet"
              : "kd-w-label kd-agenda-wrap"
          }
        >
          {body}
        </span>
      </div>
      <button
        type="button"
        className="kd-wbtn kd-w-title kd-agenda-paste"
        data-primary=""
        onClick={onPaste}
      >
        <Icon name="link" size={16} />
        {size === "S" ? "Paste link" : "Paste calendar link"}
      </button>
    </>
  );
}

/** The heading: opens the link form, to change or remove the calendar. */
function Head({
  size,
  onChange,
  children,
}: {
  size: WidgetSize;
  onChange: () => void;
  children?: ReactNode;
}) {
  return (
    <button
      type="button"
      className="kd-agenda-head kd-agenda-change"
      aria-label={`${size === "S" ? "Next" : "Next event"}. Change the calendar link`}
      onClick={onChange}
    >
      <Icon name="calendar-clock" size={16} />
      <span className="kd-w-label">{size === "S" ? "Next" : "Next event"}</span>
      {children}
    </button>
  );
}

/** The accent chip with the time to go (Figma 59:118 with Kitset timer). */
function Until({
  words,
  event,
  now,
}: {
  words: Words;
  event: AgendaEvent;
  now: number;
}) {
  return (
    <span className="kd-chip kd-w-label" data-accent="">
      <Icon name="timer" size={12} />
      {untilWord(words, event, now)}
    </span>
  );
}

function When({
  words,
  event,
  now,
  name,
}: {
  words: Words;
  event: AgendaEvent;
  now: number;
  name: string | null;
}) {
  const day = dayWord(words, event.startMs, now);
  const parts = [
    day === "Today" ? span(words, event) : `${day}, ${span(words, event)}`,
  ];
  if (name) parts.push(name);
  return <span className="kd-w-label kd-agenda-clamp">{parts.join(", ")}</span>;
}

/** The faces with an event (Figma 196:39 S, 196:47 M, 196:62 L). */
function EventFace({
  size,
  words,
  events,
  name,
  event,
  now,
  onChange,
}: {
  size: WidgetSize;
  words: Words;
  events: AgendaEvent[];
  name: string | null;
  event: AgendaEvent;
  now: number;
  onChange: () => void;
}) {
  const until = untilWord(words, event, now);
  const free = freeAfter(words, events, event);
  if (size === "S") {
    const day = dayWord(words, event.startMs, now);
    const time = words.time(new Date(event.startMs));
    const line =
      day !== "Today"
        ? `${day}, ${time}`
        : until === "Now"
          ? `${time}, now`
          : `${time}, ${until.toLowerCase()}`;
    return (
      <>
        <Head size={size} onChange={onChange} />
        <div className="kd-agenda-main">
          <span className="kd-w-display-s kd-agenda-title" data-lines="3">
            {event.title}
          </span>
          <span className="kd-w-label">{line}</span>
        </div>
        <span className="kd-w-caption">{free}</span>
      </>
    );
  }
  const head = (
    <Head size={size} onChange={onChange}>
      <Until words={words} event={event} now={now} />
    </Head>
  );
  if (size === "M") {
    return (
      <>
        {head}
        <div className="kd-agenda-row kd-agenda-grow">
          <span className="kd-agenda-dot" />
          <span className="kd-agenda-text">
            <span className="kd-w-display-s kd-agenda-clamp">
              {event.title}
            </span>
            <When words={words} event={event} now={now} name={name} />
          </span>
        </div>
        <span className="kd-w-label">{free}</span>
      </>
    );
  }
  const notes = [name ? `${name} calendar.` : null, event.location, event.notes]
    .filter((part): part is string => !!part && part.trim() !== "")
    .join(" ");
  const later = laterEvents(events, event).slice(0, 2);
  const laterDay = later[0] ? dayWord(words, later[0].startMs, now) : null;
  return (
    <>
      {head}
      <div className="kd-agenda-grow kd-agenda-stack">
        <div className="kd-agenda-big">
          <span className="kd-agenda-dot" data-big="" />
          <span className="kd-agenda-text">
            <span className="kd-w-display-m kd-agenda-clamp">
              {event.title}
            </span>
            <span className="kd-w-label">{`${dayWord(words, event.startMs, now)}, ${span(words, event)}`}</span>
            {notes !== "" && (
              <span className="kd-w-body kd-agenda-notes">{notes}</span>
            )}
          </span>
        </div>
        {laterDay && (
          <div className="kd-agenda-later">
            <span className="kd-w-label">
              {laterDay === "Today" ? "Later today" : laterDay}
            </span>
            {later.map((other) => {
              const day = dayWord(words, other.startMs, now);
              return (
                <div
                  className="kd-agenda-row"
                  key={`${other.title}-${String(other.startMs)}`}
                >
                  <span className="kd-agenda-dot" data-small="" />
                  <span className="kd-agenda-text">
                    <span className="kd-w-title kd-agenda-clamp">
                      {other.title}
                    </span>
                    <span className="kd-w-caption">
                      {day === laterDay
                        ? span(words, other)
                        : `${day}, ${span(words, other)}`}
                    </span>
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>
      <span className="kd-w-caption">{free}</span>
    </>
  );
}

/**
 * Next event (Figma 196:426): the next event on the user's calendar and how
 * long until it starts. Before a calendar link is set it asks for one
 * (State=Add calendar); the heading opens the link form again.
 */
export function NextEventWidget({
  size,
  calendar,
  core,
  agenda: fixed,
  now: fixedNow,
}: NextEventWidgetProps) {
  const heard = useCoreValue(core.read, core.listen);
  const view = fixed ?? heard;
  const events = useMemo(() => eventsOf(view), [view]);
  const now = useMinute(fixedNow);
  const [form, setForm] = useState<string | null>(null);
  const words = useMemo(
    () => wordsFor(calendar.locale, calendar.hour12),
    [calendar.locale, calendar.hour12],
  );
  const done = useCallback(() => {
    setForm(null);
  }, []);
  const change = useCallback(() => {
    setForm("");
  }, []);

  if (form !== null) {
    return (
      <div className="kd-agenda" data-size={size}>
        <LinkForm
          core={core}
          size={size}
          first={form}
          connected={view?.connected ?? false}
          onDone={done}
        />
      </div>
    );
  }

  if (!view?.connected) {
    const paste = () => {
      void core.paste().then((link) => {
        setForm(link ?? "");
      });
    };
    return (
      <div className="kd-agenda" data-size={size} data-empty="">
        <AddCalendar
          size={size}
          icon="calendar-clock"
          head={size === "S" ? "Next" : "Next event"}
          onPaste={paste}
        />
      </div>
    );
  }

  const event = nextEvent(events, now);
  if (!event) {
    const quiet =
      view.updatedMs === 0
        ? view.failed
          ? "Calendar not reached. Trying again soon."
          : "Reading the calendar"
        : "Nothing on the calendar this week";
    return (
      <div className="kd-agenda" data-size={size}>
        <Head size={size} onChange={change} />
        <span className="kd-w-label kd-agenda-wrap kd-agenda-grow">
          {quiet}
        </span>
      </div>
    );
  }

  return (
    <div className="kd-agenda" data-size={size}>
      <EventFace
        size={size}
        words={words}
        events={events}
        name={view.name ?? null}
        event={event}
        now={now}
        onChange={change}
      />
    </div>
  );
}
