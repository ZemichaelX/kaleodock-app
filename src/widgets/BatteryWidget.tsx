import { useEffect, useMemo } from "react";
import type { BatteryWidgetView_Serialize, CalendarView, PowerModeView, WidgetSize } from "../ipc/bindings";

/** The battery as the dock sends it: every field present. */
export type BatteryReading = BatteryWidgetView_Serialize;
import { Icon } from "../design/Icon";
import { shortTimeFormatter } from "../tray/clock";
import { batteryLevel } from "../tray/Tray";
import { readAgain, useReading } from "./useReading";

/** A reading that takes no argument: nothing to put together. */
const same = (arg: null): null => arg;

type Read = BatteryWidgetProps["read"];

/** Boxed, so "no battery" (null) is a reading too, unlike "not read yet". */
interface Box {
  battery: BatteryReading | null;
}

const boxes = new WeakMap<Read, () => Promise<Box>>();

/** One boxed read per `read`, so all the Battery widgets share its readings. */
function boxed(read: Read): () => Promise<Box> {
  let box = boxes.get(read);
  if (!box) {
    box = () => read().then((battery) => ({ battery }));
    boxes.set(read, box);
  }
  return box;
}

/**
 * The time left, the power mode and battery saver are read every so many
 * beats of the shared reading: they move slowly. A charger going in or out
 * and a new charge are told by the page's own battery events at once.
 */
const BEATS = 5;

/** The page's Battery Status API, which TypeScript's DOM types leave out. */
interface WithBattery {
  getBattery?: () => Promise<EventTarget>;
}

function useBatteryEvents(changed: () => void, on: boolean): void {
  useEffect(() => {
    if (!on) return undefined;
    const events = ["chargingchange", "levelchange"];
    let battery: EventTarget | undefined;
    let gone = false;
    void (navigator as WithBattery)
      .getBattery?.()
      .then((found) => {
        if (gone) return;
        battery = found;
        for (const event of events) found.addEventListener(event, changed);
      })
      .catch(() => undefined);
    return () => {
      gone = true;
      for (const event of events) battery?.removeEventListener(event, changed);
    };
  }, [changed, on]);
}

interface BatteryWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  /** The battery now, or null on a PC without one. */
  read: () => Promise<BatteryReading | null>;
  /** Battery saver's page in Windows Settings. */
  openSaver: () => void;
  /** For tests and the design shots: a fixed reading. */
  reading?: BatteryReading;
  /** For tests: the time now. */
  now?: Date;
}

/**
 * The battery, read every ten seconds and at each change while the page can
 * be seen. Null until the first reading; its `battery` is null on a PC
 * without one.
 */
export function useBattery(read: Read, fixed: BatteryReading | undefined): Box | null {
  const readBox = boxed(read);
  const changed = useMemo(
    () => () => {
      readAgain(readBox);
    },
    [readBox],
  );
  useBatteryEvents(changed, fixed === undefined);
  const fixedBox = useMemo(() => (fixed === undefined ? undefined : { battery: fixed }), [fixed]);
  return useReading(readBox, null, same, fixedBox, BEATS);
}

/** The chart's span, minutes. */
const DAY = 24 * 60;

/** "5h 10m", "45m", "2h": as the tray's tooltip writes them. */
export function duration(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return `${String(rest)}m`;
  if (rest === 0) return `${String(hours)}h`;
  return `${String(hours)}h ${String(rest)}m`;
}

const MODES: Record<PowerModeView, string> = {
  bestPowerEfficiency: "Best power efficiency",
  balanced: "Balanced",
  bestPerformance: "Best performance",
};

/** The line under the charge: the time left, the time to full, or the state. */
export function timeLine(view: BatteryReading): string {
  if (view.charging) return view.minutesToFull === null ? "Charging" : `Full in ${duration(view.minutesToFull)}`;
  if (view.plugged) return view.percent >= 100 ? "Fully charged" : "Plugged in";
  return view.minutesLeft === null ? "Working it out" : `${duration(view.minutesLeft)} left`;
}

/** The power mode, or battery saver when it's on. */
export function modeLine(view: BatteryReading): string {
  if (view.saver) return "Battery saver on";
  return view.mode === null ? "" : MODES[view.mode];
}

/** "91%, 214 cycles", or what the driver reports of it. */
export function healthLine(view: BatteryReading): string {
  if (view.health === null) return "Not reported";
  const cycles = view.cycles === null ? "" : `, ${String(view.cycles)} ${view.cycles === 1 ? "cycle" : "cycles"}`;
  return `${String(view.health)}%${cycles}`;
}

/** The liquid's surface: Figma's wave (28.3 px long, 1.35 px high). */
const WAVE = 28.3;
const SWELL = 1.35;

/** The wave across `width` plus one wave length to drift into, at `top`. */
export function wavePath(width: number, height: number, top: number): string {
  const parts = [`M0,${top.toFixed(2)}`];
  for (let x = 0, up = true; x < width + WAVE; x += WAVE / 2, up = !up) {
    const y = top + (up ? -SWELL : SWELL);
    parts.push(`Q${(x + WAVE / 4).toFixed(2)},${y.toFixed(2)} ${(x + WAVE / 2).toFixed(2)},${top.toFixed(2)}`);
  }
  const end = (Math.ceil((width + WAVE) / (WAVE / 2)) * WAVE) / 2;
  parts.push(`L${end.toFixed(2)},${String(height)}L0,${String(height)}Z`);
  return parts.join("");
}

/**
 * The gauge (Figma 428:38366 and 428:38370): a well with liquid as high as
 * the charge, in the dock's level colours. Charging, the surface drifts
 * sideways, as the tray tile's does.
 */
function Gauge({ view, width, height, radius }: { view: BatteryReading; width: number; height: number; radius: number }) {
  // A little wave shows even when full, as Figma draws it.
  const top = Math.max(SWELL + 2, height * (1 - view.percent / 100));
  const id = `kd-batt-${String(width)}`;
  return (
    <svg
      className="kd-batt-gauge"
      width={width}
      height={height}
      viewBox={`0 0 ${String(width)} ${String(height)}`}
      data-level={batteryLevel(view.percent)}
      data-moving={view.charging ? "" : undefined}
      aria-hidden="true"
    >
      <defs>
        <clipPath id={`${id}-clip`}>
          <rect width={width} height={height} rx={radius} />
        </clipPath>
        <linearGradient id={`${id}-light`} x1="0" x2="0" y1={top} y2={height} gradientUnits="userSpaceOnUse">
          <stop offset="0" className="kd-batt-light" stopOpacity="0.24" />
          <stop offset="0.6" className="kd-batt-light" stopOpacity="0" />
        </linearGradient>
      </defs>
      <g clipPath={`url(#${id}-clip)`}>
        <rect className="kd-batt-well" width={width} height={height} />
        <g className="kd-batt-wave">
          <path className="kd-batt-liquid" d={wavePath(width, height + 2, top)} />
          <path d={wavePath(width, height + 2, top)} fill={`url(#${id}-light)`} />
        </g>
      </g>
    </svg>
  );
}

/** The last day's charge as a line over a soft area, in a box 100 wide. */
export function chart(history: readonly { minutesAgo: number; percent: number }[], height: number): { line: string; area: string } {
  const points = history.filter((point) => point.minutesAgo <= DAY);
  if (points.length === 0) return { line: "", area: "" };
  const x = (minutesAgo: number) => (100 * (1 - minutesAgo / DAY)).toFixed(2);
  const y = (percent: number) => (height - 1 - (Math.min(100, Math.max(0, percent)) / 100) * (height - 2)).toFixed(2);
  const xy = points.map((point) => `${x(point.minutesAgo)},${y(point.percent)}`);
  const line = `M${xy.join("L")}`;
  const first = points[0];
  const left = first ? x(first.minutesAgo) : "0";
  return { line, area: `${line}L100,${String(height)}L${left},${String(height)}Z` };
}

/**
 * The chart's labels: each six-hour mark of the clock (00:00, 06:00...)
 * where it falls in the last day, then "Now" at the right. Marks too near
 * either end are left out so labels never collide.
 */
export function marks(now: Date, format: (date: Date) => string): { at: number; label: string }[] {
  const mark = new Date(now);
  mark.setMinutes(0, 0, 0);
  mark.setHours(mark.getHours() - (mark.getHours() % 6));
  const found: { at: number; label: string }[] = [];
  for (let i = 0; i < 5; i++) {
    const minutesAgo = (now.getTime() - mark.getTime()) / 60_000;
    const at = 1 - minutesAgo / DAY;
    const label = format(mark);
    // "6:00 pm" is wider than "18:00", and must end before "Now".
    if (at >= 0.08 && at <= (label.length > 5 ? 0.81 : 0.86)) found.unshift({ at, label });
    mark.setHours(mark.getHours() - 6);
  }
  return found;
}

function Heading({ view }: { view: BatteryReading | null }) {
  const chip = !view
    ? null
    : view.charging
      ? { icon: "lightning" as const, label: "Charging" }
      : view.plugged
        ? { icon: "battery-full" as const, label: "Plugged in" }
        : { icon: "battery-full" as const, label: "On battery" };
  return (
    <span className="kd-batt-head">
      <span className="kd-mem-title kd-w-label">
        <Icon name="lightning" size={16} />
        <span>Battery</span>
      </span>
      {chip ? (
        <span className="kd-chip kd-w-label">
          <Icon name={chip.icon} size={12} />
          {chip.label}
        </span>
      ) : null}
    </span>
  );
}

/** A PC without a battery: the widget says so instead of a gauge. */
function NoBattery({ size }: { size: WidgetSize }) {
  return (
    <div className={`kd-batt kd-batt-${size.toLowerCase()}`} data-battery="none">
      <span className="kd-batt-head">
        <span className="kd-mem-title kd-w-label">
          <Icon name="lightning" size={16} />
          <span>Battery</span>
        </span>
      </span>
      <span className="kd-batt-none">
        <span className="kd-w-title">No battery</span>
        <span className="kd-w-label">This PC runs on mains power</span>
      </span>
    </div>
  );
}

/**
 * Battery (Figma 64:1849): the charge and the time left. M adds the power
 * mode and a wide gauge; L adds the last 24 hours, battery saver and the
 * battery's health. Read from Windows on this PC, every ten seconds and at
 * each change while it can be seen; the chart is what the dock has seen since it started.
 */
export function BatteryWidget({ size, calendar, read, openSaver, reading: fixed, now }: BatteryWidgetProps) {
  const box = useBattery(read, fixed);
  const { locale, hour12 } = calendar;
  const time = useMemo(() => shortTimeFormatter({ locale, hour12, seconds: false }), [locale, hour12]);
  if (box !== null && box.battery === null) return <NoBattery size={size} />;
  const view = box?.battery ?? null;
  // Empty until the first reading, so the layout doesn't jump.
  const waiting = view ? undefined : "";
  const percent = view ? `${String(view.percent)}%` : "";

  if (size === "S") {
    return (
      <div className="kd-batt kd-batt-s" data-waiting={waiting}>
        <span className="kd-batt-head">
          <span className="kd-mem-title kd-w-label">
            <Icon name="lightning" size={16} />
            <span>Battery</span>
          </span>
        </span>
        <span className="kd-batt-s-body">
          <span className="kd-batt-figures">
            <span className="kd-w-display-l">{percent}</span>
            <span className="kd-w-label kd-batt-primary">{view ? timeLine(view) : ""}</span>
          </span>
          {/* "100%" is wide: the gauge keeps its distance. */}
          {view ? <Gauge view={view} width={view.percent >= 100 ? 28 : 36} height={100} radius={10} /> : null}
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kd-batt kd-batt-m" data-waiting={waiting}>
        <Heading view={view} />
        <span className="kd-batt-m-body">
          <span className="kd-batt-m-figures">
            <span className="kd-batt-figures">
              <span className="kd-w-display-l">{percent}</span>
              <span className="kd-w-title kd-batt-primary">{view ? timeLine(view) : ""}</span>
            </span>
            <span className="kd-w-label">{view ? modeLine(view) : ""}</span>
          </span>
          {view ? <Gauge view={view} width={104} height={96} radius={11} /> : null}
        </span>
      </div>
    );
  }

  const clock = now ?? new Date();
  const second = view
    ? !view.plugged && view.unpluggedMinutesAgo !== null
      ? `Unplugged at ${time(new Date(clock.getTime() - view.unpluggedMinutesAgo * 60_000))}`
      : modeLine(view)
    : "";
  const { line, area } = chart(view?.history ?? [], 64);
  return (
    <div className="kd-batt kd-batt-l" data-waiting={waiting}>
      <Heading view={view} />
      <div className="kd-batt-l-body">
        <span className="kd-batt-l-top">
          <span className="kd-w-display-xl">{percent}</span>
          <span className="kd-batt-l-time">
            <span className="kd-w-title kd-batt-primary">{view ? timeLine(view) : ""}</span>
            <span className="kd-w-label">{second}</span>
          </span>
        </span>
        <span className="kd-batt-chart">
          <svg className="kd-spark" viewBox="0 0 100 64" preserveAspectRatio="none" height={64} aria-hidden="true">
            <path d={area} className="kd-spark-area" />
            <path d={line} className="kd-spark-line kd-batt-chart-line" vectorEffect="non-scaling-stroke" />
          </svg>
          <span className="kd-batt-marks kd-w-caption" aria-hidden="true">
            {marks(clock, time).map((mark) => (
              <span key={mark.label} style={{ left: `${(mark.at * 100).toFixed(2)}%` }}>
                {mark.label}
              </span>
            ))}
            <span className="kd-batt-now">Now</span>
          </span>
        </span>
        <span className="kd-batt-panel">
          <span className="kd-batt-saver">
            <span className="kd-w-title kd-batt-primary">Battery saver</span>
            <button
              type="button"
              role="switch"
              className="kd-toggle"
              aria-checked={view?.saver ?? false}
              aria-label="Battery saver, in Windows Settings"
              onClick={openSaver}
            >
              <span className="kd-toggle-knob" />
            </button>
          </span>
          <span className="kd-batt-health kd-w-label">
            <span>Health</span>
            <span className="kd-batt-primary">{view ? healthLine(view) : ""}</span>
          </span>
        </span>
      </div>
    </div>
  );
}
