import { useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconSize } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import type { CalendarView, WeatherHour, WeatherView, WidgetSize } from "../../ipc/bindings";
import { localesOf, shortTimeFormatter } from "../../tray/clock";
import { Picker, useWeather } from "../WeatherWidget";
import type { WeatherCore } from "../WeatherWidget";
import { PLACE_CHANGED, current, isPlace } from "../weather";
import type { Place } from "../weather";
import { sharedPlace } from "./forecast";
import { load, save } from "./keep";
import { Head, Quiet } from "./parts";

export interface ForecastProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: WeatherCore;
  /** For tests and the design shots. */
  now?: number | undefined;
}

/** MET answers anew about every half hour: past this the forecast is an old one. */
const OLD = 90 * 60_000;

const placeOf = (id: number): Place => load(id, isPlace) ?? sharedPlace();

/** This widget's city: its own once picked, and until then the one the others show. */
export function usePlace(id: number): [Place, (place: Place) => void] {
  const [place, setPlace] = useState(() => placeOf(id));
  useEffect(() => {
    const again = () => {
      const next = placeOf(id);
      setPlace((was) => (was.latitude === next.latitude && was.longitude === next.longitude ? was : next));
    };
    window.addEventListener(PLACE_CHANGED, again);
    window.addEventListener("storage", again);
    return () => {
      window.removeEventListener(PLACE_CHANGED, again);
      window.removeEventListener("storage", again);
    };
  }, [id]);
  const pick = useCallback(
    (next: Place) => {
      save(id, next);
      setPlace(next);
      window.dispatchEvent(new Event(PLACE_CHANGED));
    },
    [id],
  );
  return [place, pick];
}

/** Times and weekdays in the user's own way of writing them. */
export function useWords(calendar: CalendarView) {
  return useMemo(() => {
    const locales = localesOf(calendar.locale);
    const short = new Intl.DateTimeFormat(locales, { weekday: "short" });
    const long = new Intl.DateTimeFormat(locales, { weekday: "long" });
    return {
      locale: calendar.locale,
      time: shortTimeFormatter({ locale: calendar.locale, hour12: calendar.hour12, seconds: false }),
      weekday: (date: Date) => short.format(date),
      longDay: (date: Date) => long.format(date),
    };
  }, [calendar.locale, calendar.hour12]);
}

export interface Ready {
  view: WeatherView;
  now: number;
  hour: WeatherHour;
  place: Place;
  /** "Read at 14:02" once the forecast is an old one. */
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
  iconSize = 16,
  children,
}: ForecastProps & {
  /** The widget's name, for Narrator. */
  name: string;
  label: (city: string) => string;
  icon: IconName;
  iconSize?: IconSize;
  children: (ready: Ready) => ReactNode;
}) {
  const [place, pick] = usePlace(id);
  const [picking, setPicking] = useState(false);
  const reading = useWeather(core, place, undefined);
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
  const head = (extra?: ReactNode) => (
    <Head
      mark={<Icon name={icon} size={iconSize} />}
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
  const view = reading?.view ?? null;
  const now = fixed ?? reading?.at ?? 0;
  const hour = view && current(view, now);
  if (!view || !hour) {
    return (
      <Quiet size={size} head={head()}>
        {reading ? "Weather not reached. Trying again soon." : "Reading the weather"}
      </Quiet>
    );
  }
  const read = view.updatedMs ?? 0;
  const old = now - read > OLD ? `Read at ${words.time(new Date(read))}` : null;
  return children({ view, now, hour, place, old, words, head });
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
