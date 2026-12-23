import { useEffect, useMemo, useState } from "react";
import { Icon } from "../design/Icon";
import type { CalendarView, KeepAwakeSwitches, KeepAwakeView, WidgetSize } from "../ipc/bindings";
import { shortTimeFormatter } from "../tray/clock";

/** What Keep awake asks of the core. */
export interface KeepAwakeCore {
  read: () => Promise<KeepAwakeView>;
  listen: (listener: (view: KeepAwakeView) => void) => Promise<() => void>;
  /** For `minutes` (60 or 120), or until stopped with null. */
  start: (minutes: number | null) => void;
  stop: () => void;
  setSwitches: (switches: KeepAwakeSwitches) => void;
}

interface KeepAwakeWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: KeepAwakeCore;
  /** For tests and the design shots: a fixed state and time. */
  state?: KeepAwakeView;
  now?: number;
}

/** The quick durations (Figma 101:815). */
export const DURATIONS: readonly { minutes: number | null; label: string }[] = [
  { minutes: 60, label: "1 h" },
  { minutes: 120, label: "2 h" },
  { minutes: null, label: "Until I stop" },
];

const MINUTE = 60_000;

/** Whole minutes left, rounded up: 1 second left still reads 0:01. */
export function minutesLeft(untilMs: number, now: number): number {
  return Math.max(0, Math.ceil((untilMs - now) / MINUTE));
}

/** "1:40", as S and L show it. */
export function clockLeft(minutes: number): string {
  return `${String(Math.floor(minutes / 60))}:${String(minutes % 60).padStart(2, "0")}`;
}

/** "1h 40m", as M shows it; "40m" under an hour, "2h" on the hour. */
export function wordsLeft(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return `${String(rest)}m`;
  return rest === 0 ? `${String(hours)}h` : `${String(hours)}h ${String(rest)}m`;
}

/** Keep awake as the page knows it: read once, then told of changes. */
export function useKeepAwake(core: Pick<KeepAwakeCore, "read" | "listen">, fixed: KeepAwakeView | undefined): KeepAwakeView | null {
  const [view, setView] = useState<KeepAwakeView | null>(fixed ?? null);
  useEffect(() => {
    if (fixed) return undefined;
    let live = true;
    let unlisten: (() => void) | null = null;
    void core
      .listen((next) => {
        if (live) setView(next);
      })
      .then((stop) => {
        if (live) unlisten = stop;
        else stop();
      });
    void core.read().then((next) => {
      if (live) setView(next);
    });
    return () => {
      live = false;
      unlisten?.();
    };
  }, [core, fixed]);
  return fixed ?? view;
}

/**
 * The time now, moving on when the minutes left change: one timer a
 * minute while it runs and can be seen, none while off or hidden.
 */
export function useNow(untilMs: number | null, fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    if (fixed !== undefined || untilMs === null) return undefined;
    let timer = 0;
    const tick = () => {
      window.clearTimeout(timer);
      const at = Date.now();
      setNow(at);
      const left = untilMs - at;
      if (left > 0 && document.visibilityState === "visible") {
        timer = window.setTimeout(tick, (left % MINUTE) + 20);
      }
    };
    tick();
    const wake = () => {
      if (document.visibilityState === "visible") tick();
      else window.clearTimeout(timer);
    };
    document.addEventListener("visibilitychange", wake);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", wake);
    };
  }, [untilMs, fixed]);
  return fixed ?? now;
}

function Toggle({ on, label, onChange }: { on: boolean; label: string; onChange: (on: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      className="kd-toggle"
      aria-checked={on}
      aria-label={label}
      onClick={() => {
        onChange(!on);
      }}
    >
      <span className="kd-toggle-knob" />
    </button>
  );
}

function Heading({ view, core }: { view: KeepAwakeView | null; core: KeepAwakeCore }) {
  const on = view?.on ?? false;
  return (
    <span className="kd-awake-head">
      <span className="kd-mem-title kd-w-label">
        <Icon name="coffee" size={16} />
        <span>Keep awake</span>
      </span>
      <Toggle
        on={on}
        label="Keep awake"
        onChange={(next) => {
          if (next) core.start(view?.minutes ?? 60);
          else core.stop();
        }}
      />
    </span>
  );
}

/** 1 h, 2 h, Until I stop: picking one starts it for that long. */
function Durations({ view, core }: { view: KeepAwakeView | null; core: KeepAwakeCore }) {
  return (
    <span className="kd-awake-tabs" role="radiogroup" aria-label="How long">
      {DURATIONS.map((choice) => {
        const picked = view ? view.minutes === choice.minutes : false;
        return (
          <button
            key={choice.label}
            type="button"
            role="radio"
            aria-checked={picked}
            className="kd-awake-tab kd-w-label"
            onClick={() => {
              core.start(choice.minutes);
            }}
          >
            {choice.label}
          </button>
        );
      })}
    </span>
  );
}

/** The ring (Figma 101:834): what is left of the time, full until stopped. */
function Ring({ share }: { share: number }) {
  const radius = 56;
  const length = 2 * Math.PI * radius;
  return (
    <svg className="kd-awake-ring" width="120" height="120" viewBox="0 0 120 120" aria-hidden="true">
      <circle className="kd-awake-ring-track" cx="60" cy="60" r={radius} />
      {share > 0 ? (
        <circle
          className="kd-awake-ring-left"
          cx="60"
          cy="60"
          r={radius}
          strokeDasharray={`${String(length * share)} ${String(length)}`}
          transform="rotate(-90 60 60)"
        />
      ) : null}
    </svg>
  );
}

/**
 * Keep awake (Figma 101:1220): stops the PC, and the screen if asked, from
 * sleeping for a set time. S shows the time left, M adds quick durations,
 * L adds options for the screen, power and lock. The dock holds a Windows
 * power request; it ends with the dock, so a quit or a crash never leaves
 * the PC awake.
 */
export function KeepAwakeWidget({ size, calendar, core, state, now: fixedNow }: KeepAwakeWidgetProps) {
  const view = useKeepAwake(core, state);
  const until = view?.on ? (view.untilMs ?? null) : null;
  const now = useNow(until, fixedNow);
  const { locale, hour12 } = calendar;
  const time = useMemo(() => shortTimeFormatter({ locale, hour12, seconds: false }), [locale, hour12]);
  const on = view?.on ?? false;
  const left = until === null ? null : minutesLeft(until, now);
  const at = until === null ? "" : time(new Date(until));
  const paused = view?.paused ?? false;
  const screen = view?.switches.screenOn ?? true;
  const waiting = view ? undefined : "";

  // S: the time left, and one switch for it all (named for what it keeps
  // on, as Figma 101:792 has it).
  if (size === "S") {
    const figure = !on ? "Off" : left === null ? "On" : clockLeft(left);
    const line = !view
      ? ""
      : !on
        ? "Sleeps as usual"
        : paused
          ? "Paused on battery"
          : left === null
            ? "until you stop it"
            : `left, until ${at}`;
    return (
      <div className="kd-awake kd-awake-s" data-waiting={waiting}>
        <span className="kd-awake-head">
          <span className="kd-mem-title kd-w-label">
            <Icon name="coffee" size={16} />
            <span>Keep awake</span>
          </span>
        </span>
        <span className="kd-awake-figures">
          <span className="kd-w-display-l">{view ? figure : ""}</span>
          <span className="kd-w-label">{line}</span>
        </span>
        <span className="kd-awake-row">
          <span className="kd-w-label kd-awake-primary">{screen ? "Screen on" : "PC awake"}</span>
          <Toggle
            on={on}
            label={screen ? "Keep awake, screen on" : "Keep awake"}
            onChange={(next) => {
              if (next) core.start(view?.minutes ?? 60);
              else core.stop();
            }}
          />
        </span>
      </div>
    );
  }

  const untilWords = left === null ? "until you stop it" : `until ${at}`;

  if (size === "M") {
    const figure = !on ? "Off" : left === null ? "On" : wordsLeft(left);
    const line = !view
      ? ""
      : !on
        ? "Your PC sleeps as usual"
        : paused
          ? "Paused until you plug in"
          : `${screen ? "Screen stays on" : "Awake"} ${untilWords}`;
    return (
      <div className="kd-awake kd-awake-m" data-waiting={waiting}>
        <Heading view={view} core={core} />
        <span className="kd-awake-m-body">
          <span className="kd-w-display-l">{view ? figure : ""}</span>
          <span className="kd-w-label">{line}</span>
        </span>
        <Durations view={view} core={core} />
      </div>
    );
  }

  const total = view?.minutes ?? null;
  const share = !on ? 0 : left === null || total === null ? 1 : Math.min(1, left / total);
  const started = view?.startedMs ?? null;
  const title = !view ? "" : !on ? "Sleeping as usual" : paused ? "Paused until you plug in" : `Awake ${untilWords}`;
  const body = !view
    ? ""
    : !on
      ? "Pick how long to keep the PC awake."
      : `Started at ${started === null ? "" : time(new Date(started))}. Normal sleep comes back after.`;
  const switches = view?.switches ?? { screenOn: true, pluggedOnly: false, stopOnLock: true };
  const set = (change: Partial<KeepAwakeSwitches>) => {
    core.setSwitches({ ...switches, ...change });
  };
  return (
    <div className="kd-awake kd-awake-l" data-waiting={waiting}>
      <Heading view={view} core={core} />
      <span className="kd-awake-l-body">
        <span className="kd-awake-l-now">
          <span className="kd-awake-dial">
            <Ring share={share} />
            <span className="kd-awake-dial-figures">
              <span className="kd-w-display-l">{!view ? "" : !on ? "Off" : left === null ? "On" : clockLeft(left)}</span>
              <span className="kd-w-label">{on && left !== null ? "left" : ""}</span>
            </span>
          </span>
          <span className="kd-awake-l-words">
            <span className="kd-w-title kd-awake-primary">{title}</span>
            <span className="kd-w-label">{body}</span>
          </span>
        </span>
        <Durations view={view} core={core} />
        <span className="kd-awake-options">
          <span className="kd-awake-option">
            <span className="kd-w-body kd-awake-primary">Keep the screen on</span>
            <Toggle
              on={switches.screenOn}
              label="Keep the screen on"
              onChange={(next) => {
                set({ screenOn: next });
              }}
            />
          </span>
          <span className="kd-awake-option">
            <span className="kd-w-body kd-awake-primary">Only while plugged in</span>
            <Toggle
              on={switches.pluggedOnly}
              label="Only while plugged in"
              onChange={(next) => {
                set({ pluggedOnly: next });
              }}
            />
          </span>
          <span className="kd-awake-option">
            <span className="kd-w-body kd-awake-primary">Stop when I lock the PC</span>
            <Toggle
              on={switches.stopOnLock}
              label="Stop when I lock the PC"
              onChange={(next) => {
                set({ stopOnLock: next });
              }}
            />
          </span>
        </span>
      </span>
    </div>
  );
}
