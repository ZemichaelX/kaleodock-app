import { memo, useEffect, useMemo, useState } from "react";
import { Icon } from "../design/Icon";
import type { CalendarView, WidgetSize } from "../ipc/bindings";
import { localesOf, shortTimeFormatter, untilNextTick } from "../tray/clock";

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
 * ("Africa/Nairobi" is Nairobi), or none for a zone with no city ("UTC").
 */
export function zoneCity(zone: string | undefined): string | null {
  if (!zone?.includes("/")) return null;
  const city = zone.slice(zone.lastIndexOf("/") + 1).replaceAll("_", " ");
  return city.length > 0 ? city : null;
}

/** Now, moving on every whole second while the widget can be seen. */
function useNow(fixed: Date | undefined): Date {
  const [now, setNow] = useState(() => fixed ?? new Date());
  useEffect(() => {
    if (fixed) return undefined;
    let timer = 0;
    const tick = () => {
      const at = new Date();
      setNow(at);
      timer = window.setTimeout(tick, untilNextTick(at, true));
    };
    const start = () => {
      window.clearTimeout(timer);
      if (document.visibilityState === "visible") tick();
    };
    start();
    // Covered or minimised: no ticks at all until the page shows again.
    document.addEventListener("visibilitychange", start);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", start);
    };
  }, [fixed]);
  return fixed ?? now;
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

/** The dial: 60 ticks, three hands and the accent hub. */
export function ClockFace({ size, date }: { size: WidgetSize; date: Date }) {
  const d = DIAMETER[size];
  const angles = handAngles(date);
  const hand = (name: "hourHand" | "minuteHand" | "secondHand", angle: number) => {
    const spec = FACE[name];
    return <Line className={name === "secondHand" ? "kd-clock-second" : "kd-clock-hand"} angle={angle} from={-spec.tail * d} to={spec.tip * d} width={spec.width * d} />;
  };
  return (
    <svg className="kd-clock-face" width={d} height={d} viewBox={`${String(-d / 2)} ${String(-d / 2)} ${String(d)} ${String(d)}`} aria-hidden="true">
      <circle className="kd-clock-dial" r={d / 2} />
      <Ticks d={d} />
      {hand("hourHand", angles.hour)}
      {hand("minuteHand", angles.minute)}
      {hand("secondHand", angles.second)}
      <circle className="kd-clock-hub" r={FACE.hub * d} />
    </svg>
  );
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
  const now = useNow(at);
  const { locale, hour12 } = calendar;
  const { time, day } = useMemo(
    () => ({
      time: shortTimeFormatter({ locale, hour12, seconds: false }),
      day: new Intl.DateTimeFormat(localesOf(locale), { weekday: "long", day: "numeric", month: "long" }),
    }),
    [locale, hour12],
  );
  // Read on every tick: the page's Intl follows a time zone change in
  // Windows, and the place should follow it the same second.
  const city = zoneCity(zone ?? Intl.DateTimeFormat().resolvedOptions().timeZone);
  const face = <ClockFace size={size} date={now} />;

  if (size === "S") {
    return (
      <div className="kd-clock-s">
        <div className="kd-clock-dial-room">{face}</div>
        {city && <span className="kd-w-label">{city}</span>}
      </div>
    );
  }
  if (size === "M") {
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
          <span className="kd-w-display-xl">{time(now)}</span>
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
        <span className="kd-w-label">{city ? `${day.format(now)}, ${city}` : day.format(now)}</span>
      </div>
    </div>
  );
}
