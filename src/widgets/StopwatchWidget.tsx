import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../design/Icon";
import type { WidgetSize } from "../ipc/bindings";
import { IconButton } from "./IconButton";
import type { Watch } from "./stopwatch";
import {
  keyOf,
  ZERO,
  currentLap,
  elapsed,
  formatLap,
  formatTime,
  lap,
  load,
  marks,
  pause,
  running,
  save,
  shownLaps,
  start,
} from "./stopwatch";

interface StopwatchWidgetProps {
  id: number;
  size: WidgetSize;
  /** For tests and the design shots: a fixed state and time. */
  watch?: Watch;
  now?: number;
}

/** How often the tenths move while it runs and can be seen. */
const TICK = 100;

/** The widget's stopwatch, saved on every change. */
/** Widget `id`'s stopwatch, kept in storage and in step with the dock's tile of it. */
export function useWatch(id: number, fixed: Watch | undefined): [Watch, (change: (watch: Watch) => Watch) => void] {
  const [watch, setWatch] = useState<Watch>(() => load(id));
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    const key = keyOf(id);
    const heard = (event: StorageEvent) => {
      if (event.key === key) setWatch(load(id));
    };
    window.addEventListener("storage", heard);
    return () => {
      window.removeEventListener("storage", heard);
    };
  }, [id, fixed]);
  const change = (next: (watch: Watch) => Watch) => {
    setWatch((was) => {
      const now = next(was);
      save(id, now);
      return now;
    });
  };
  return [fixed ?? watch, change];
}

/** The time now, moving on every tenth while it runs and can be seen. */
function useNow(on: boolean, fixed: number | undefined): number {
  const [now, setNow] = useState(() => fixed ?? Date.now());
  useEffect(() => {
    // Stopped, the time doesn't move: nothing to tick.
    if (fixed !== undefined || !on) return undefined;
    let timer = 0;
    const go = () => {
      window.clearInterval(timer);
      setNow(Date.now());
      if (document.visibilityState === "visible") {
        timer = window.setInterval(() => {
          setNow(Date.now());
        }, TICK);
      }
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

function StateChip({ on }: { on: boolean }) {
  return (
    <span className="kd-chip kd-w-label" data-accent={on ? "" : undefined}>
      <span className="kd-chip-dot" />
      {on ? "Running" : "Paused"}
    </span>
  );
}

function Heading({ chip }: { chip?: ReactNode }) {
  return (
    <span className="kd-watch-head">
      <span className="kd-mem-title kd-w-label">
        <Icon name="timer" size={16} />
        <span>Stopwatch</span>
      </span>
      {chip}
    </span>
  );
}

/**
 * Stopwatch (Figma 101:2352): S is the running time, M adds lap and
 * pause, L lists laps with the fastest and slowest marked. It runs in the
 * widget, on this PC; each Stopwatch widget has its own.
 */
export function StopwatchWidget({ id, size, watch: fixed, now: fixedNow }: StopwatchWidgetProps) {
  const [watch, change] = useWatch(id, fixed);
  const on = running(watch);
  const now = useNow(on, fixedNow);
  const total = elapsed(watch, now);
  const started = total > 0 || on;
  const lapNumber = watch.laps.length + 1;

  const toggle = () => {
    const at = Date.now();
    change((was) => (running(was) ? pause(was, at) : start(was, at)));
  };
  const addLap = () => {
    const at = Date.now();
    change((was) => lap(was, at));
  };
  const reset = () => {
    change(() => ZERO);
  };
  const playPause = (big: boolean) => (
    <IconButton icon={on ? "pause" : "play"} label={on ? "Pause" : "Start"} big={big} accent onClick={toggle} />
  );
  // While it runs the second button takes a lap; stopped, it resets.
  const second = (big: boolean) =>
    on ? (
      <IconButton icon="flag" label="Lap" big={big} onClick={addLap} />
    ) : (
      <IconButton icon="rotate-left" label="Reset" big={big} disabled={!started} onClick={reset} />
    );
  const chip = started ? <StateChip on={on} /> : null;

  if (size === "S") {
    const line = !started ? "Not started" : on ? `Lap ${String(lapNumber)}` : `Lap ${String(lapNumber)}, paused`;
    return (
      <div className="kd-watch kd-watch-s">
        <Heading />
        <span className="kd-watch-figures">
          <span className={`${total < 3_600_000 ? "kd-w-display-l" : "kd-w-display-m"} kd-watch-time`}>{formatTime(total)}</span>
          <span className="kd-w-label">{line}</span>
        </span>
        <span className="kd-watch-buttons">
          {playPause(false)}
          {second(false)}
        </span>
      </div>
    );
  }

  if (size === "M") {
    const last = watch.laps.at(-1);
    return (
      <div className="kd-watch kd-watch-m">
        <Heading chip={chip} />
        <span className="kd-watch-m-body">
          <span className="kd-w-display-l kd-watch-time">{formatTime(total)}</span>
          <span className="kd-watch-buttons">
            {second(true)}
            {playPause(true)}
          </span>
        </span>
        <span className="kd-watch-lap">
          <span className="kd-w-label">{last === undefined ? "No laps yet" : `Lap ${String(watch.laps.length)}`}</span>
          <span className="kd-w-title kd-watch-primary">{last === undefined ? "" : formatLap(last)}</span>
        </span>
      </div>
    );
  }

  const { fastest, slowest } = marks(watch.laps);
  const rows = shownLaps(watch.laps, 3);
  return (
    <div className="kd-watch kd-watch-l">
      <Heading chip={chip} />
      <span className="kd-watch-l-body">
        <span className="kd-w-display-xl kd-watch-time">{formatTime(total)}</span>
        <span className="kd-watch-laps" role="list" aria-label="Laps">
          {started ? (
            <span className="kd-watch-lap" role="listitem" aria-label={`Lap ${String(lapNumber)}, ${formatLap(currentLap(watch, now))}, ${on ? "running" : "paused"}`}>
              <span className="kd-w-label kd-watch-lap-name">Lap {lapNumber}</span>
              <StateChip on={on} />
              <span className="kd-w-title kd-watch-primary">{formatLap(currentLap(watch, now))}</span>
            </span>
          ) : null}
          {rows.map((at) => {
            const ms = watch.laps[at] ?? 0;
            const mark = at === slowest ? ", slowest" : at === fastest ? ", fastest" : "";
            return (
              <span className="kd-watch-lap" role="listitem" aria-label={`Lap ${String(at + 1)}, ${formatLap(ms)}${mark}`} key={at}>
                <span className="kd-w-label kd-watch-lap-name">Lap {at + 1}</span>
                {at === slowest ? (
                  <span className="kd-chip kd-w-label" data-state="low">
                    <Icon name="arrow-down" size={12} />
                    Slowest
                  </span>
                ) : at === fastest ? (
                  <span className="kd-chip kd-w-label" data-state="ok">
                    <Icon name="arrow-up" size={12} />
                    Fastest
                  </span>
                ) : null}
                <span className="kd-w-title kd-watch-primary">{formatLap(ms)}</span>
              </span>
            );
          })}
        </span>
        <span className="kd-watch-actions">
          <button type="button" className="kd-wbtn kd-w-title" disabled={!on} onClick={addLap}>
            <Icon name="flag" size={16} />
            Lap
          </button>
          <button type="button" className="kd-wbtn kd-w-title" disabled={!started} onClick={reset}>
            <Icon name="rotate-left" size={16} />
            Reset
          </button>
          <span className="kd-watch-gap" />
          {playPause(true)}
        </span>
      </span>
    </div>
  );
}
