import { memo, useEffect, useMemo, useState } from "react";
import { Icon } from "../design/Icon";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import { apart } from "./apart";
import { localesOf, shortTimeFormatter } from "../tray/clock";
import { listen, useTick } from "./local/ticker";
import { halfFirst } from "./local/when";
import { dates, homeZone } from "../zone/dates";
import { useZone } from "../zone/zone";

/**
 * The face, in fractions of its diameter, as the Figma faces draw it at
 * every size (S 108, M 132, L 233.5): ticks from the rim at 0.44, hands
 * from a short tail behind the centre.
 */
export const FACE = {
  rim: 0.44,
  /** 12, 3, 6 and 9: ink, long and heavy. */
  cardinal: { inner: 0.355, width: 0.018 },
  /** The other hours: secondary ink. S keeps them at 1.5 px. */
  hour: { inner: 0.385, width: 0.012, least: 1.5 },
  /** The minutes between: tertiary ink, a hairline. */
  minute: { inner: 0.415, width: 0.006, least: 1 },
  hourHand: { tip: 0.25, tail: 0.05, width: 0.036 },
  minuteHand: { tip: 0.37, tail: 0.05, width: 0.024 },
  /** In the Scene accent. */
  secondHand: { tip: 0.4, tail: 0.09, width: 0.01 },
  hub: 0.0275,
} as const;

/** The face's diameter at each size (Figma 169:36, 169:111, 169:178). */
const DIAMETER: Record<WidgetSize, number> = { S: 108, M: 132, L: 233.5 };

/** The angles of the hands, degrees clockwise from 12. */
export function handAngles(date: Date): { hour: number; minute: number; second: number } {
  const second = date.getSeconds();
  const minute = date.getMinutes() + second / 60;
  const hour = (date.getHours() % 12) + minute / 60;
  return { hour: hour * 30, minute: minute * 6, second: second * 6 };
}

/**
 * The place the clock is set for: the city of the Windows time zone
 * ("Africa/Nairobi" is Nairobi), or none for a zone with no city ("UTC", "Etc/UTC").
 */
export function zoneCity(zone: string | undefined): string | null {
  if (!zone?.includes("/") || zone.startsWith("Etc/")) return null;
  const city = zone.slice(zone.lastIndexOf("/") + 1).replaceAll("_", " ");
  return city.length > 0 ? city : null;
}

/** How often the hour and minute hands move, ms: half a degree, under a pixel at the largest dial. */
const STEP = 5000;

const stepOf = (ms: number): number => ms - (ms % STEP);

/**
 * Now, moving on every STEP on the one timer the local widgets share. The
 * second hand has a tick of its own, so the rest of the widget isn't drawn
 * again every second.
 */
function useSteps(fixed: Date | undefined): Date {
  const [step, setStep] = useState(() => stepOf(Date.now()));
  useEffect(() => {
    if (fixed) return undefined;
    return listen("second", (ms) => {
      setStep(stepOf(ms));
    });
  }, [fixed]);
  return useMemo(() => fixed ?? new Date(step), [fixed, step]);
}

function Line({ angle, from, to, width, className }: { angle: number; from: number; to: number; width: number; className: string }) {
  return (
    <line
      className={className}
      x1={0}
      y1={-from}
      x2={0}
      y2={-to}
      strokeWidth={width}
      strokeLinecap="round"
      transform={`rotate(${String(angle)})`}
    />
  );
}

/** The 60 ticks: drawn once per size, not on every second. */
const Ticks = memo(function Ticks({ d }: { d: number }) {
  const ticks = Array.from({ length: 60 }, (_, index) => {
    const angle = index * 6;
    if (index % 15 === 0) {
      return <Line key={index} className="kd-clock-cardinal" angle={angle} from={FACE.rim * d} to={FACE.cardinal.inner * d} width={FACE.cardinal.width * d} />;
    }
    if (index % 5 === 0) {
      return <Line key={index} className="kd-clock-hour" angle={angle} from={FACE.rim * d} to={FACE.hour.inner * d} width={Math.max(FACE.hour.least, FACE.hour.width * d)} />;
    }
    return <Line key={index} className="kd-clock-minute" angle={angle} from={FACE.rim * d} to={FACE.minute.inner * d} width={Math.max(FACE.minute.least, FACE.minute.width * d)} />;
  });
  return <g>{ticks}</g>;
});

const boxOf = (d: number): string => `${String(-d / 2)} ${String(-d / 2)} ${String(d)} ${String(d)}`;

/**
 * The second hand and the hub, on a layer of their own (widgets.css): a
 * tick draws this layer again, and not the dial and the card under it.
 * Turning the layer instead would be cheaper still, but leaves the hand
 * soft and pale at 100%.
 */
function SecondHand({ d, fixed }: { d: number; fixed: Date | undefined }) {
  const now = useTick("second", fixed?.getTime());
  const { tip, tail, width } = FACE.secondHand;
  return (
    <svg className="kd-clock-sweep" width={d} height={d} viewBox={boxOf(d)} aria-hidden="true">
      <Line className="kd-clock-second" angle={handAngles(new Date(now)).second} from={-tail * d} to={tip * d} width={width * d} />
      <circle className="kd-clock-hub" r={FACE.hub * d} />
    </svg>
  );
}

/** The dial: 60 ticks, three hands and the accent hub. `fixed` holds the second hand still. */
function ClockFace({ size, date, fixed }: { size: WidgetSize; date: Date; fixed: Date | undefined }) {
  const d = DIAMETER[size];
  const angles = handAngles(date);
  const hand = (name: "hourHand" | "minuteHand", angle: number) => {
    const spec = FACE[name];
    return <Line className="kd-clock-hand" angle={angle} from={-spec.tail * d} to={spec.tip * d} width={spec.width * d} />;
  };
  return (
    <div className="kd-clock-both">
      <svg className="kd-clock-face" width={d} height={d} viewBox={boxOf(d)} aria-hidden="true">
        <circle className="kd-clock-dial" r={d / 2} />
        <Ticks d={d} />
        {hand("hourHand", angles.hour)}
        {hand("minuteHand", angles.minute)}
      </svg>
      <SecondHand d={d} fixed={fixed} />
    </div>
  );
}

/** The time's figures, and "PM" apart from them on a 12-hour clock. */
function splitTime(locale: string, hour12: boolean): (date: Date) => { figures: string; half: string; first: boolean } {
  const format = dates(localesOf(locale), { hour: hour12 ? "numeric" : "2-digit", minute: "2-digit", hour12 });
  return (date) => {
    const parts = format.formatToParts(date);
    const text = (half: boolean) =>
      parts
        .filter((part) => (part.type === "dayPeriod") === half)
        .map((part) => part.value)
        .join("")
        .trim();
    const half = text(true);
    return { figures: text(false), half, first: halfFirst({ half, before: parts[0]?.type === "dayPeriod" }) };
  };
}

interface AnalogClockProps {
  size: WidgetSize;
  calendar: CalendarView;
  /** For tests and the design shots: the moment to show. Now otherwise. */
  at?: Date;
  /** For tests: the time zone. The PC's otherwise. */
  zone?: string;
}

/**
 * Analog clock (Figma 169:1841): the PC time on a dial with the second hand
 * in the Scene accent. S names the place, M adds the time and date beside
 * the dial, L a large dial with the time and date under it.
 */
export function AnalogClock({ size, calendar, at, zone }: AnalogClockProps) {
  const now = useSteps(at);
  useZone();
  const place = zone ?? homeZone();
  const { locale, hour12 } = calendar;
  const { time, split, day } = useMemo(
    () => ({
      time: shortTimeFormatter({ locale, hour12, seconds: false }),
      split: splitTime(locale, hour12),
      day: dates(localesOf(locale), { weekday: "long", day: "numeric", month: "long" }),
    }),
    [locale, hour12],
  );
  const city = zoneCity(place);
  const face = <ClockFace size={size} date={now} fixed={at} />;

  if (size === "S") {
    return (
      <div className="kd-clock-s">
        <div className="kd-clock-dial-room">{face}</div>
        {city && <span className="kd-w-label">{city}</span>}
      </div>
    );
  }
  if (size === "M") {
    // "PM" stands beside the figures as a word, as on the Clock: all in the
    // figures' size it is wider than the room next to the dial.
    const { figures, half, first } = split(now);
    const small = half && <span className="kd-w-title">{half}</span>;
    return (
      <div className="kd-clock-m">
        {face}
        <div className="kd-clock-text">
          {city && (
            <span className="kd-clock-place kd-w-label">
              <Icon name="map-pin" size={16} />
              {city}
            </span>
          )}
          <span className="kd-clock-time">
            {first && small}
            <span className="kd-w-display-xl">{figures}</span>
            {!first && small}
          </span>
          <span className="kd-w-label">{day.format(now)}</span>
        </div>
      </div>
    );
  }
  return (
    <div className="kd-clock-l">
      <div className="kd-clock-dial-room">{face}</div>
      <div className="kd-clock-under">
        <span className="kd-w-display-m">{time(now)}</span>
        <span className="kd-w-label">{city ? `${apart(day.format(now))}, ${city}` : day.format(now)}</span>
      </div>
    </div>
  );
}
