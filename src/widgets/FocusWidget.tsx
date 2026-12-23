import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../design/Icon";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import { shortTimeFormatter } from "../tray/clock";
import { IconButton } from "./IconButton";
import type { SessionEnded } from "../notifications/types";
import type { Focus, Phase } from "./focus";
import {
  keyOf,
  ROUNDS,
  choose,
  endsOf,
  hoursMinutes,
  left,
  load,
  minutesSeconds,
  pause,
  ready,
  running,
  save,
  settle,
  skip,
  start,
  todayMs,
  wholeOf,
} from "./focus";

interface FocusWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  /** For tests and the design shots: a fixed state and time. */
  focus?: Focus;
  now?: number;
  /** A round or a break ran out by itself: the core posts its toast. */
  onEnded?: ((session: SessionEnded) => void) | undefined;
}

/** Widget `id`'s timer, kept in storage and in step with the dock's tile of it. */
export function useFocus(
  id: number,
  fixed: Focus | undefined,
): [Focus, (change: (focus: Focus, now: number) => Focus) => void] {
  const [focus, setFocus] = useState<Focus>(
    () => fixed ?? load(id, Date.now()),
  );
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    const key = keyOf(id);
    const heard = (event: StorageEvent) => {
      if (event.key === key) setFocus(load(id, Date.now()));
    };
    window.addEventListener("storage", heard);
    return () => {
      window.removeEventListener("storage", heard);
    };
  }, [id, fixed]);
  const change = (next: (focus: Focus, now: number) => Focus) => {
    setFocus((was) => {
      const now = next(was, Date.now());
      save(id, now);
      return now;
    });
  };
  return [fixed ?? focus, change];
}

/**
 * Tells each round and break that runs out by itself, as it does: one wait to
 * its end, none while the timer is paused. What ended before the page was
 * there is not told. The Island tells the same ends, and the core posts one
 * toast for both.
 */
function useEnded(id: number, focus: Focus, onEnded: ((session: SessionEnded) => void) | undefined) {
  useEffect(() => {
    if (!onEnded) return undefined;
    const now = Date.now();
    const waits = endsOf(focus)
      .filter(({ at }) => at > now)
      .map(({ phase, minutes, at }) =>
        window.setTimeout(() => {
          onEnded({ kind: phase, key: `focus:${String(id)}`, minutes, endedAt: at });
        }, at - now),
      );
    return () => {
      for (const wait of waits) window.clearTimeout(wait);
    };
  }, [id, focus, onEnded]);
}

/** The time now, moving on every second while it runs and can be seen. */
function useNow(on: boolean, fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    if (fixed !== undefined || !on) return undefined;
    let timer: number | undefined;
    const go = () => {
      window.clearInterval(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      setNow(Date.now());
      timer = window.setInterval(() => {
        setNow(Date.now());
      }, 1000);
    };
    go();
    document.addEventListener("visibilitychange", go);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", go);
    };
  }, [on, fixed]);
  return fixed ?? now;
}

/** The ring (Figma 63:500): the part of this phase that has gone. */
function Ring({
  px,
  gone,
  children,
}: {
  px: number;
  gone: number;
  children: ReactNode;
}) {
  const stroke = px >= 120 ? 12 : 8;
  const radius = (px - stroke) / 2;
  const length = 2 * Math.PI * radius;
  const centre = px / 2;
  return (
    <span className="kd-focus-dial" style={{ width: px, height: px }}>
      <svg
        className="kd-focus-ring"
        width={px}
        height={px}
        viewBox={`0 0 ${String(px)} ${String(px)}`}
        aria-hidden="true"
      >
        <circle
          className="kd-focus-ring-track"
          cx={centre}
          cy={centre}
          r={radius}
          strokeWidth={stroke}
        />
        {gone > 0 ? (
          <circle
            className="kd-focus-ring-gone"
            cx={centre}
            cy={centre}
            r={radius}
            strokeWidth={stroke}
            strokeDasharray={`${String(length * Math.min(1, gone))} ${String(length)}`}
            transform={`rotate(-90 ${String(centre)} ${String(centre)})`}
          />
        ) : null}
      </svg>
      <span className="kd-focus-figures">{children}</span>
    </span>
  );
}

/** The rounds (Figma 63:495): done, this one as a bar, to come. */
function Rounds({ round }: { round: number }) {
  return (
    <span
      className="kd-focus-rounds"
      role="img"
      aria-label={`Round ${String(round)} of ${String(ROUNDS)}`}
    >
      {Array.from({ length: ROUNDS }, (_, at) => (
        <span
          key={at}
          data-at={at + 1 < round ? "done" : at + 1 === round ? "now" : "later"}
        />
      ))}
    </span>
  );
}

/** What M says under the round. */
export function status(
  focus: Focus,
  now: number,
  time: (date: Date) => string,
): string {
  if (running(focus)) {
    const at = time(new Date(now + left(focus, now)));
    return focus.phase === "focus" ? `Break at ${at}` : `Focus at ${at}`;
  }
  if (ready(focus))
    return focus.phase === "focus" ? "Not started" : "Break not started";
  return "Paused";
}

/**
 * Focus timer (Figma 63:948): rounds of focus and break, 25 minutes and 5,
 * with 15 after the fourth round. S is the time left, M adds the round and
 * pause, L adds Focus and Break tabs and today's focus time. It runs in the
 * widget, on this PC; each Focus widget has its own.
 */
export function FocusWidget({
  id,
  size,
  calendar,
  focus: fixed,
  now: fixedNow,
  onEnded,
}: FocusWidgetProps) {
  const [stored, change] = useFocus(id, fixed);
  useEnded(id, stored, fixed ? undefined : onEnded);
  const now = useNow(running(stored), fixedNow);
  const focus = settle(stored, now);
  const time = useMemo(
    () =>
      shortTimeFormatter({
        locale: calendar.locale,
        hour12: calendar.hour12,
        seconds: false,
      }),
    [calendar.locale, calendar.hour12],
  );
  const whole = wholeOf(focus);
  const rest = left(focus, now);
  const on = running(focus);
  const dialPx = size === "L" ? 120 : 88;
  const dial = (
    <Ring px={dialPx} gone={1 - rest / whole}>
      <span className="kd-w-display-s kd-focus-left">
        {minutesSeconds(rest)}
      </span>
      <span
        className={size === "L" ? "kd-w-label" : "kd-w-caption"}
      >{`of ${String(whole / 60_000)} min`}</span>
    </Ring>
  );
  const head = (
    <span className="kd-mem-title kd-w-label">
      <Icon name="target" size={16} />
      <span>{focus.phase === "focus" ? "Focus" : "Break"}</span>
    </span>
  );

  if (size === "S") {
    return (
      <div className="kd-focus kd-focus-s">
        {head}
        <span className="kd-focus-centre">{dial}</span>
      </div>
    );
  }

  const toggle = (
    <button
      type="button"
      className="kd-wbtn kd-w-title"
      data-primary={size === "L" ? "" : undefined}
      onClick={() => {
        change((was, at) =>
          running(settle(was, at)) ? pause(was, at) : start(was, at),
        );
      }}
    >
      <Icon name={on ? "pause" : "play"} size={16} />
      {on ? "Pause" : "Start"}
    </button>
  );
  const skipButton = (
    <IconButton
      icon="next"
      label={focus.phase === "focus" ? "Skip to the break" : "Skip the break"}
      onClick={() => {
        change(skip);
      }}
    />
  );

  if (size === "M") {
    return (
      <div className="kd-focus kd-focus-m">
        {head}
        <span className="kd-focus-body">
          {dial}
          <span className="kd-focus-side">
            <span className="kd-focus-words">
              <span className="kd-w-display-s">{`Round ${String(focus.round)} of ${String(ROUNDS)}`}</span>
              <span className="kd-w-label">{status(focus, now, time)}</span>
            </span>
            <Rounds round={focus.round} />
            <span className="kd-focus-actions">
              {toggle}
              {skipButton}
            </span>
          </span>
        </span>
      </div>
    );
  }

  const tab = (phase: Phase, label: string) => (
    <button
      type="button"
      role="tab"
      className="kd-focus-tab kd-w-label"
      aria-selected={focus.phase === phase}
      onClick={() => {
        change((was, at) => choose(was, phase, at));
      }}
    >
      {label}
    </button>
  );
  return (
    <div className="kd-focus kd-focus-l">
      {head}
      <span className="kd-focus-body">
        <span className="kd-focus-row">
          <span
            className="kd-focus-tabs"
            role="tablist"
            aria-label="Focus or break"
          >
            {tab("focus", "Focus")}
            {tab("break", "Break")}
          </span>
          <Rounds round={focus.round} />
        </span>
        {dial}
        <span className="kd-focus-row">
          <span className="kd-focus-today">
            <span className="kd-w-label">Today</span>
            <span className="kd-w-title">
              {hoursMinutes(todayMs(focus, now))}
            </span>
          </span>
          <span className="kd-focus-actions">
            {skipButton}
            {toggle}
          </span>
        </span>
      </span>
    </div>
  );
}
