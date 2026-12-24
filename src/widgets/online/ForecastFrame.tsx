import { useMemo, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import type { CalendarView, WeatherHour, WeatherView, WidgetSize } from "../../ipc/bindings";
import { localesOf } from "../../tray/clock";
import { apart } from "../apart";
import { NO_CITY, Picker, SetCity, noWeather } from "../WeatherWidget";
import { useWeather } from "../useWeather";
import type { WeatherCore } from "../useWeather";
import { current, hourFormatter } from "../weather";
import type { Place } from "../weather";
import { Head, Quiet } from "./parts";
import { usePlace } from "./usePlace";
import { stale } from "./words";
import { useMinute } from "../useMinute";
import { dates } from "../../zone/dates";

export interface ForecastProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: WeatherCore;
  /** For tests and the design shots. */
  now?: number | undefined;
}

/** Times and weekdays in the user's own way of writing them. */
export function useWords(calendar: CalendarView) {
  return useMemo(() => {
    const locales = localesOf(calendar.locale);
    const short = dates(locales, { weekday: "short" });
    const long = dates(locales, { weekday: "long" });
    const hour = hourFormatter({ locale: calendar.locale, hour12: calendar.hour12 });
    return {
      locale: calendar.locale,
      time: (date: Date) => apart(hour(date)),
      weekday: (date: Date) => apart(short.format(date)),
      longDay: (date: Date) => apart(long.format(date)),
    };
  }, [calendar.locale, calendar.hour12]);
}

export interface Ready {
  view: WeatherView;
  now: number;
  hour: WeatherHour;
  place: Place;
  /** "Offline, 2 h old" once the forecast is an old one. */
  old: string | null;
  words: ReturnType<typeof useWords>;
  head: (children?: ReactNode) => ReactNode;
}

/**
 * What the four forecast widgets share: the city behind the heading and
 * its search, the reading, and what to say before there is one.
 */
export function Forecast({
  id,
  size,
  calendar,
  core,
  now: fixed,
  name,
  label,
  icon,
  sign = icon,
  children,
}: ForecastProps & {
  /** The widget's name, for Narrator. */
  name: string;
  label: (city: string) => string;
  icon: IconName;
  /** What stands beside its name, before there is a city to name. */
  sign?: IconName;
  children: (ready: Ready) => ReactNode;
}) {
  const [place, pick] = usePlace(id, core.search);
  const [picking, setPicking] = useState(false);
  const reading = useWeather(core, place);
  const now = useMinute(fixed);
  const words = useWords(calendar);
  if (picking) {
    return (
      <div className="kd-weather" data-size={size}>
        <Picker
          core={core}
          room={size === "S" ? 2 : size === "M" ? 3 : 6}
          onPick={(next) => {
            pick(next);
            setPicking(false);
          }}
          onCancel={() => {
            setPicking(false);
          }}
        />
      </div>
    );
  }
  if (!place) {
    return (
      <Quiet
        size={size}
        head={
          <Head
            mark={<Icon name={sign} size={16} />}
            label={name}
            opens="Set your city"
            onOpen={() => {
              setPicking(true);
            }}
          />
        }
        foot={
          place === null ? (
            <SetCity
              onClick={() => {
                setPicking(true);
              }}
            />
          ) : null
        }
      >
        {place === null ? NO_CITY : noWeather(null)}
      </Quiet>
    );
  }
  const head = (extra?: ReactNode) => (
    <Head
      mark={<Icon name={icon} size={16} />}
      label={label(place.name)}
      name={`${name}, ${place.name}`}
      opens="Choose another city"
      onOpen={() => {
        setPicking(true);
      }}
    >
      {extra}
    </Head>
  );
  const view = reading?.value ?? null;
  const hour = view && current(view, now);
  if (!reading || !view || !hour) {
    return (
      <Quiet size={size} head={head()}>
        {noWeather(reading)}
      </Quiet>
    );
  }
  return children({ view, now, hour, place, old: stale(reading, now), words, head });
}

/** MET's credit at the foot of every L, as its licence asks. */
export function Credit({ children }: { children?: ReactNode }) {
  return (
    <span className="kd-on-credit kd-w-caption">
      <span className="kd-on-clip">{children}</span>
      <span className="kd-on-stay">Weather: MET Norway</span>
    </span>
  );
}

/** One line with an icon at the foot of a face. */
export function Line({ icon, children }: { icon: IconName; children: ReactNode }) {
  return (
    <span className="kd-on-line">
      <Icon name={icon} size={16} />
      <span className="kd-w-caption kd-on-clip">{children}</span>
    </span>
  );
}

/** Bars from the floor up, 0 to 1 each, one of them marked. */
export function Bars({ bars, peak, height, words }: { bars: readonly number[]; peak: number; height: number; words: string }) {
  return (
    <span className="kd-on-columns" style={{ height }} role="img" aria-label={words}>
      {bars.map((bar, index) => (
        <span
          key={index}
          data-peak={index === peak ? "" : undefined}
          style={{ height: Math.max(3, Math.round(Math.min(1, bar) * height)) }}
        />
      ))}
    </span>
  );
}
