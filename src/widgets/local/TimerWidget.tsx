import { useEffect, useMemo, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { shortTimeFormatter } from "../../tray/clock";
import { IconButton } from "../IconButton";
import { Glyph } from "./Glyph";
import { chime } from "./chime";
import { Chip, ChipButton, Head, Ring, TextButton } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import type { Timer, Timers } from "./timers";
import {
  MINUTE,
  addMinute,
  begin,
  change,
  clockOf,
  done,
  left,
  parseLength,
  press,
  raise,
  ready,
  reset,
  running,
  timerStore,
  untilEnds,
} from "./timers";

interface TimerWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  /** The widgets window takes the keyboard, so the fields get the typing. */
  takeKeyboard: () => void;
  /** For tests and the design shots: fixed timers and time. */
  timers?: Timers;
  now?: number;
}

const QUICK = [5, 10, 25] as const;

/** Sounds when a timer ends, whether or not the widget can be seen. */
function useRing(timers: Timers, fixed: boolean): void {
  useEffect(() => {
    if (fixed) return undefined;
    const waits = untilEnds(timers, Date.now()).map((ms) =>
      window.setTimeout(() => {
        chime();
      }, ms),
    );
    return () => {
      for (const wait of waits) window.clearTimeout(wait);
    };
  }, [timers, fixed]);
}

/** Name and length of a new timer (no Figma state). */
function Editor({ size, takeKeyboard, onStart, onCancel }: {
  size: WidgetSize;
  takeKeyboard: () => void;
  onStart: (name: string, length: number) => void;
  onCancel: () => void;
}) {
  const [name, setName] = useState("");
  const [length, setLength] = useState("");
  const ms = parseLength(length);
  useEffect(() => {
    takeKeyboard();
  }, [takeKeyboard]);
  return (
    <form
      className="kl-form"
      data-size={size}
      onSubmit={(event) => {
        event.preventDefault();
        if (ms !== null) onStart(name.trim(), ms);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onCancel();
      }}
    >
      <span className="kl-form-fields">
        <input
          className="kl-field kd-w-label"
          autoFocus
          inputMode="numeric"
          placeholder="Minutes, or 1:30"
          aria-label="Length in minutes"
          value={length}
          onChange={(event) => {
            setLength(event.target.value);
          }}
        />
        <input
          className="kl-field kd-w-label"
          placeholder="Name"
          aria-label="Name"
          maxLength={24}
          value={name}
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
      </span>
      <span className="kl-actions">
        <button type="submit" className="kd-wbtn kd-w-title" data-primary="" disabled={ms === null}>
          Start
        </button>
        <button type="button" className="kd-wbtn kd-w-title" onClick={onCancel}>
          Cancel
        </button>
      </span>
    </form>
  );
}

const nameOf = (timer: Timer) => (timer.name === "" ? "Timer" : timer.name);

/**
 * Timer (Figma 101:1806): S is the time left in a ring, M adds when it ends
 * and the buttons, L more timers and Quick start. A chime when one ends.
 * Everything stays in the widget, on this PC.
 */
export function TimerWidget({ id, size, calendar, takeKeyboard, timers: fixed, now: fixedNow }: TimerWidgetProps) {
  const [timers, set] = useStore(timerStore, id, fixed);
  const [editing, setEditing] = useState(false);
  // The clock stops once nothing counts.
  const now = useTick((at) => (timers.some((timer) => running(timer, at)) ? "second" : null), fixedNow);
  useRing(timers, fixed !== undefined);
  const time = useMemo(
    () => shortTimeFormatter({ locale: calendar.locale, hour12: calendar.hour12, seconds: false }),
    [calendar.locale, calendar.hour12],
  );
  const main = timers[0];
  if (!main) return null;

  const start = (name: string, length: number) => {
    set((was, at) => begin(was, name, length, at));
    setEditing(false);
  };

  if (editing) {
    return (
      <div className="kl" data-size={size}>
        {size === "S" ? null : <Head icon="hourglass" title="New timer" />}
        <Editor size={size} takeKeyboard={takeKeyboard} onStart={start} onCancel={() => { setEditing(false); }} />
      </div>
    );
  }

  const rest = left(main, now);
  const on = running(main, now);
  const over = done(main, now);
  const toggle = () => {
    set((was, at) => change(was, main.id, (timer) => press(timer, at)));
  };
  const verb = on ? "Pause" : over ? "Start again" : "Start";
  const status = over ? "Done" : on ? `Ends at ${time(new Date(now + rest))}` : ready(main) ? "Not started" : "Paused";
  const of = `of ${clockOf(main.length)}`;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <button type="button" className="kl-plain kl-head" aria-label={`${nameOf(main)}. New timer`} onClick={() => { setEditing(true); }}>
          <span className="kl-title kd-w-label">
            <Glyph name="hourglass" size={16} />
            <span>{nameOf(main)}</span>
          </span>
        </button>
        <button type="button" className="kl-plain kl-centre" aria-label={`${verb} ${nameOf(main)}, ${clockOf(rest)} left`} onClick={toggle}>
          <Ring px={88} stroke={6} share={rest / main.length}>
            <span className="kl-ring-value" data-long={rest > 3_599_000 ? "" : undefined}>{clockOf(rest)}</span>
            <span className="kd-w-caption">{over ? "Done" : on || ready(main) ? of : "Paused"}</span>
          </Ring>
        </button>
      </div>
    );
  }

  const controls = (
    <>
      <IconButton icon={on ? "pause" : "play"} label={verb} big accent onClick={toggle} />
      <IconButton
        icon="rotate-left"
        label="Reset"
        big
        disabled={ready(main)}
        onClick={() => {
          set((was) => change(was, main.id, reset));
        }}
      />
    </>
  );
  const more = (
    <TextButton onClick={() => { set((was, at) => change(was, main.id, (timer) => addMinute(timer, at))); }}>+1 min</TextButton>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="timer" title="Timer" />
        <span className="kl-beside">
          <Ring px={88} stroke={7} share={rest / main.length}>
            <span className="kl-ring-value" data-long={rest > 3_599_000 ? "" : undefined}>{clockOf(rest)}</span>
            <span className="kd-w-caption">{of}</span>
          </Ring>
          <span className="kl-stack">
            <button type="button" className="kl-plain kl-stack" aria-label={`${nameOf(main)}, ${status}. New timer`} onClick={() => { setEditing(true); }}>
              <span className="kl-title kd-w-label">
                <Glyph name="hourglass" size={16} />
                <span>{nameOf(main)}</span>
              </span>
              <span className="kd-w-title">{status}</span>
            </button>
            <span className="kl-actions">
              {controls}
              {more}
            </span>
          </span>
        </span>
      </div>
    );
  }

  const count = timers.filter((timer) => running(timer, now)).length;
  return (
    <div className="kl" data-size="L">
      <Head icon="hourglass" title="Timers">
        {count > 0 ? <Chip accent>{`${String(count)} running`}</Chip> : null}
      </Head>
      <span className="kl-body">
        <span className="kl-beside kl-timer-main">
          <Ring px={120} stroke={10} share={rest / main.length}>
            <span className="kl-ring-value" data-big="" data-long={rest > 3_599_000 ? "" : undefined}>{clockOf(rest)}</span>
            <span className="kd-w-label kl-timer-name">{nameOf(main)}</span>
          </Ring>
          <span className="kl-stack kl-stack-12">
            <span className="kd-w-title">{status}</span>
            <span className="kl-actions">{controls}</span>
            {more}
          </span>
        </span>
        {timers.slice(1).map((timer) => (
          <button
            key={timer.id}
            type="button"
            className="kl-plain kl-well kl-timer-row"
            aria-label={`${nameOf(timer)}, ${clockOf(left(timer, now))} left. Show in the ring`}
            onClick={() => { set((was) => raise(was, timer.id)); }}
          >
            <span className="kl-title kd-w-title">
              <Glyph name="hourglass" size={16} />
              <span>{nameOf(timer)}</span>
            </span>
            <span className="kl-bar" aria-hidden="true">
              <span style={{ width: `${String((1 - left(timer, now) / timer.length) * 100)}%` }} />
            </span>
            <span className="kd-w-title kl-figure">{done(timer, now) ? "Done" : clockOf(left(timer, now))}</span>
          </button>
        ))}
      </span>
      <span className="kl-actions kl-quick">
        <span className="kd-w-label">Quick start</span>
        {QUICK.map((minutes) => (
          <ChipButton key={minutes} icon="timer" onClick={() => { start("", minutes * MINUTE); }}>
            {`${String(minutes)} min`}
          </ChipButton>
        ))}
        <ChipButton icon="add" label="New timer" onClick={() => { setEditing(true); }} />
      </span>
    </div>
  );
}
