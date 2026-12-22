import { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import type { IconSize } from "../design/Icon";
import type { IconName } from "../design/icons";
import type {
  CalendarView,
  CityView,
  WeatherView,
  WidgetSize,
} from "../ipc/bindings";
import { localesOf, shortTimeFormatter } from "../tray/clock";
import type { Place } from "./weather";
import {
  current,
  days,
  degrees,
  loadPlace,
  rainLine,
  savePlace,
  sky,
  today,
  upcoming,
} from "./weather";

/** What the Weather widget asks of the core. */
export interface WeatherCore {
  read: (latitude: number, longitude: number) => Promise<WeatherView | null>;
  search: (query: string) => Promise<CityView[]>;
  /** The widgets window takes the keyboard, so the search field gets the typing. */
  takeKeyboard: () => void;
}

interface WeatherWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: WeatherCore;
  /** For tests and the design shots: a fixed place, reading and time. */
  place?: Place;
  weather?: WeatherView | null;
  now?: number;
}

/** How often a forecast is asked for while the widget can be seen; the dock asks MET less often. */
const EVERY = 10 * 60_000;
/** Again after nothing came back. */
const RETRY = 30_000;

interface Reading {
  place: Place;
  view: WeatherView | null;
  at: number;
  tried: boolean;
}

/**
 * The forecast for the place: read when the place changes, then every 10
 * minutes while the widgets can be seen, sooner after a miss. No timer
 * while hidden.
 */
export function useWeather(
  core: Pick<WeatherCore, "read">,
  place: Place,
  fixed: WeatherView | null | undefined,
): Reading | null {
  const [reading, setReading] = useState<Reading | null>(null);
  useEffect(() => {
    if (fixed !== undefined) return undefined;
    let live = true;
    let timer: number | undefined;
    const go = () => {
      window.clearTimeout(timer);
      timer = undefined;
      if (document.visibilityState !== "visible") return;
      void core.read(place.latitude, place.longitude).then((view) => {
        if (!live) return;
        setReading((was) => ({
          place,
          view: view ?? (was?.place === place ? was.view : null),
          at: Date.now(),
          tried: true,
        }));
        timer = window.setTimeout(go, view ? EVERY : RETRY);
      });
    };
    go();
    document.addEventListener("visibilitychange", go);
    return () => {
      live = false;
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", go);
    };
  }, [core, place, fixed]);
  if (fixed !== undefined) return { place, view: fixed, at: 0, tried: true };
  return reading?.place === place ? reading : null;
}

/** The city search (no Figma state): a field and the cities that match, from the list in the app. The forecast widgets use it too. */
export function Picker({
  core,
  room,
  onPick,
  onCancel,
}: {
  core: WeatherCore;
  room: number;
  onPick: (place: Place) => void;
  onCancel: () => void;
}) {
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<CityView[]>([]);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    core.takeKeyboard();
    field.current?.focus();
  }, [core]);
  useEffect(() => {
    let live = true;
    const asked = query.trim();
    void (asked === "" ? Promise.resolve([]) : core.search(asked)).then(
      (cities) => {
        if (live) setFound(cities);
      },
    );
    return () => {
      live = false;
    };
  }, [core, query]);
  return (
    <div
      className="kd-weather-pick"
      onKeyDown={(event) => {
        if (event.key === "Escape") onCancel();
      }}
    >
      <label className="kd-weather-search">
        <Icon name="search" size={16} />
        <input
          ref={field}
          className="kd-w-label"
          type="text"
          value={query}
          placeholder="Search for a city"
          aria-label="Search for a city"
          spellCheck={false}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
          onKeyDown={(event) => {
            const first = found[0];
            if (event.key === "Enter" && first) {
              onPick({
                name: first.name,
                latitude: first.latitude ?? 0,
                longitude: first.longitude ?? 0,
              });
            }
          }}
        />
      </label>
      <span className="kd-weather-found" role="list">
        {found.slice(0, room).map((city) => (
          <button
            key={`${city.name} ${String(city.latitude)} ${String(city.longitude)}`}
            type="button"
            role="listitem"
            className="kd-weather-city kd-w-label"
            aria-label={[city.name, city.country].filter(Boolean).join(", ")}
            onClick={() => {
              onPick({
                name: city.name,
                latitude: city.latitude ?? 0,
                longitude: city.longitude ?? 0,
              });
            }}
          >
            <span className="kd-weather-city-name">{city.name}</span>
            <span className="kd-weather-city-country">{city.country}</span>
          </button>
        ))}
      </span>
      <button
        type="button"
        className="kd-wbtn kd-w-title kd-weather-cancel"
        onClick={onCancel}
      >
        Cancel
      </button>
    </div>
  );
}

function HourCell({
  label,
  symbol,
  temperature,
  fahrenheit,
  now,
}: {
  label: string;
  symbol: string;
  temperature: number;
  fahrenheit: boolean;
  now?: boolean;
}) {
  return (
    <span className="kd-weather-hour">
      <span className="kd-w-caption" data-now={now ? "" : undefined}>
        {label}
      </span>
      <Icon name={sky(symbol).icon} size={20} />
      <span className="kd-w-title">{degrees(temperature, fahrenheit)}</span>
    </span>
  );
}

/**
 * Weather (Figma 62:897): one city's weather from MET Norway. S is the
 * temperature and sky, M adds the next four hours, L adds feels-like, rain
 * chance, three days and the next rain, with MET's credit. Press the city
 * to choose another; the city list is in the app, so the search stays on
 * the PC. Goes online only for this widget, and the dock asks MET no more
 * often than MET allows.
 */
export function WeatherWidget({
  id,
  size,
  calendar,
  core,
  place: fixedPlace,
  weather,
  now: fixedNow,
}: WeatherWidgetProps) {
  const [stored, setStored] = useState<Place>(
    () => fixedPlace ?? loadPlace(id),
  );
  const place = fixedPlace ?? stored;
  const [picking, setPicking] = useState(false);
  const reading = useWeather(core, place, weather);
  const now = fixedNow ?? reading?.at ?? 0;
  const time = useMemo(
    () =>
      shortTimeFormatter({
        locale: calendar.locale,
        hour12: calendar.hour12,
        seconds: false,
      }),
    [calendar.locale, calendar.hour12],
  );
  const weekday = useMemo(
    () =>
      new Intl.DateTimeFormat(localesOf(calendar.locale), { weekday: "short" }),
    [calendar.locale],
  );

  if (picking) {
    return (
      <div className="kd-weather" data-size={size}>
        <Picker
          core={core}
          room={size === "S" ? 2 : size === "M" ? 3 : 6}
          onPick={(next) => {
            savePlace(id, next);
            setStored(next);
            setPicking(false);
          }}
          onCancel={() => {
            setPicking(false);
          }}
        />
      </div>
    );
  }

  const view = reading?.view ?? null;
  const hour = view ? current(view, now) : null;
  const fahrenheit = view?.fahrenheit ?? false;
  const city = (glyph: IconName, px: IconSize) => (
    <button
      type="button"
      className="kd-weather-place kd-w-label"
      aria-label={`${place.name}. Choose another city`}
      onClick={() => {
        setPicking(true);
      }}
    >
      <Icon name={glyph} size={px} />
      <span>{place.name}</span>
    </button>
  );

  if (!view || !hour) {
    return (
      <div className="kd-weather" data-size={size} data-quiet="">
        {city("map-pin", 16)}
        <span className="kd-weather-wait kd-w-label">
          {reading?.tried
            ? "Weather not reached. Trying again soon."
            : "Reading the weather"}
        </span>
      </div>
    );
  }

  const { icon, words } = sky(hour.symbol);
  const day = today(view, now);
  const highLow = day
    ? `H ${degrees(day.max, fahrenheit)}  L ${degrees(day.min, fahrenheit)}`
    : "";

  if (size === "S") {
    return (
      <div className="kd-weather" data-size="S">
        {city(icon, 20)}
        <span className="kd-weather-now">
          <span className="kd-w-display-l">
            {degrees(hour.temperature ?? 0, fahrenheit)}
          </span>
          <span className="kd-w-label kd-weather-words">{words}</span>
          <span className="kd-w-label kd-weather-hl">{highLow}</span>
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kd-weather" data-size="M">
        {city("map-pin", 16)}
        <span className="kd-weather-body">
          <span className="kd-weather-now">
            <span className="kd-w-display-l">
              {degrees(hour.temperature ?? 0, fahrenheit)}
            </span>
            <span className="kd-w-label kd-weather-words">{words}</span>
          </span>
          <span className="kd-weather-hours">
            {upcoming(view, now, 4).map((next) => (
              <HourCell
                key={next.timeMs}
                label={time(new Date(next.timeMs ?? 0))}
                symbol={next.symbol}
                temperature={next.temperature ?? 0}
                fahrenheit={fahrenheit}
              />
            ))}
          </span>
        </span>
      </div>
    );
  }

  const ahead = days(view, now, 3);
  const low = Math.min(...ahead.map((one) => one.min));
  const high = Math.max(...ahead.map((one) => one.max));
  const spread = high - low || 1;
  return (
    <div className="kd-weather" data-size="L">
      <span className="kd-weather-top">
        <span className="kd-weather-now">
          {city("map-pin", 16)}
          <span className="kd-w-display-xl">
            {degrees(hour.temperature ?? 0, fahrenheit)}
          </span>
          <span className="kd-w-label kd-weather-words">{words}</span>
        </span>
        <span className="kd-weather-facts kd-w-label">
          <span>
            <Icon
              name={fahrenheit ? "temperature" : "temperature-celsius"}
              size={16}
            />
            {`Feels ${degrees(hour.feels ?? 0, fahrenheit)}`}
          </span>
          <span>
            <Icon name="sun" size={16} />
            {highLow}
          </span>
          <span>
            <Icon name="drop" size={16} />
            {`Rain ${String(Math.round(hour.chance ?? day?.chance ?? 0))}%`}
          </span>
        </span>
      </span>
      <span className="kd-weather-hours">
        <HourCell
          label="Now"
          symbol={hour.symbol}
          temperature={hour.temperature ?? 0}
          fahrenheit={fahrenheit}
          now
        />
        {upcoming(view, now, 5).map((next) => (
          <HourCell
            key={next.timeMs}
            label={time(new Date(next.timeMs ?? 0))}
            symbol={next.symbol}
            temperature={next.temperature ?? 0}
            fahrenheit={fahrenheit}
          />
        ))}
      </span>
      <span className="kd-weather-days">
        {ahead.map((one) => (
          <span key={one.start} className="kd-weather-day">
            <span className="kd-w-title kd-weather-day-name">
              {weekday.format(new Date(one.start))}
            </span>
            <Icon name={sky(one.symbol).icon} size={20} />
            <span className="kd-w-label kd-weather-day-low">
              {degrees(one.min, fahrenheit)}
            </span>
            <span className="kd-weather-day-bar">
              <span
                style={{
                  left: `${String(((one.min - low) / spread) * 100)}%`,
                  right: `${String(((high - one.max) / spread) * 100)}%`,
                }}
              />
            </span>
            <span className="kd-w-label kd-weather-day-high">
              {degrees(one.max, fahrenheit)}
            </span>
          </span>
        ))}
      </span>
      <span className="kd-weather-rain kd-w-caption">
        <Icon name="drop" size={16} />
        <span>{rainLine(view, now, time)}</span>
      </span>
      <span className="kd-weather-credit kd-w-caption">
        Weather: MET Norway
      </span>
    </div>
  );
}
