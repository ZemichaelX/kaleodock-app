import { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../design/Icon";
import type { IconSize } from "../design/Icon";
import type { IconName } from "../design/icons";
import type {
  CalendarView,
  CityView,
  WeatherHour,
  WeatherView,
  WidgetSize,
} from "../ipc/bindings";
import { localesOf } from "../tray/clock";
import { useOnline } from "./online/core";
import type { Reading } from "./online/core";
import { usePlace } from "./online/usePlace";
import type { PlaceNow } from "./online/usePlace";
import { missing, stale } from "./online/words";
import { useMinute } from "./useMinute";
import type { DayRange, Place } from "./weather";
import {
  current,
  days,
  degrees,
  rainLine,
  savePlace,
  sky,
  today,
  upcoming,
  hourFormatter,
} from "./weather";
import { dates } from "../zone/dates";

/** What the Weather widget asks of the core. */
export interface WeatherCore {
  read: (latitude: number, longitude: number) => Promise<Reading<WeatherView>>;
  /** Windows is back on the network. */
  backOnline: () => Promise<unknown>;
  search: (query: string) => Promise<CityView[]>;
  /** The widgets window takes the keyboard, so the search field gets the typing. */
  takeKeyboard: () => void;
}

interface WeatherWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: WeatherCore;
  /** For tests and the design shots. */
  now?: number;
}

/** The forecast for the place, asked for again when MET's answer runs out. */
export function useWeather(
  core: Pick<WeatherCore, "read" | "backOnline">,
  place: PlaceNow,
): Reading<WeatherView> | null {
  const read = useMemo(() => (place ? () => core.read(place.latitude, place.longitude) : null), [core, place]);
  return useOnline(read, core.backOnline);
}

/** What stands in for the forecast: it is on its way, or why it isn't. */
export function noWeather(reading: Reading<WeatherView> | null): string {
  if (reading?.value && reading.clockWrong) return "This PC's clock is wrong, so there is no hour to show.";
  return reading === null || reading.health === "waiting" || reading.health === "good"
    ? "Reading the weather"
    : missing("MET Norway", reading);
}

/** What it says before it knows a city, over the button that picks one. */
export const NO_CITY = "Set your city to see the weather.";

/** That button. */
export function SetCity({ onClick }: { onClick: () => void }) {
  return (
    <button type="button" className="kd-wbtn kd-w-title kd-weather-set" data-primary="" onClick={onClick}>
      Set city
    </button>
  );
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

/**
 * "Rain 40%", or "Rain 2.4 mm" for what is left of today: MET gives the
 * chance for few places outside the Nordic countries. Null when it says
 * neither.
 */
function rainFact(hour: WeatherHour, day: DayRange | null, locale: string): string | null {
  const chance = hour.chance ?? day?.chance ?? null;
  if (chance !== null) return `Rain ${String(Math.round(chance))}%`;
  const amount = day?.rainMm ?? null;
  if (amount === null) return null;
  return `Rain ${new Intl.NumberFormat(localesOf(locale), { maximumFractionDigits: amount < 10 ? 1 : 0 }).format(amount)} mm`;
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
  now: fixedNow,
}: WeatherWidgetProps) {
  const [place, pick] = usePlace(id, core.search, savePlace);
  const [picking, setPicking] = useState(false);
  const reading = useWeather(core, place);
  const now = useMinute(fixedNow);
  const time = useMemo(
    () =>
      hourFormatter({ locale: calendar.locale, hour12: calendar.hour12 }),
    [calendar.locale, calendar.hour12],
  );
  const weekday = useMemo(
    () =>
      dates(localesOf(calendar.locale), { weekday: "short" }),
    [calendar.locale],
  );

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
      <div className="kd-weather" data-size={size} data-quiet="">
        <span className="kd-weather-place kd-w-label">
          <Icon name="map-pin" size={16} />
          <span>Weather</span>
        </span>
        <span className="kd-weather-wait kd-w-label" role="status">
          {place === null ? NO_CITY : noWeather(null)}
        </span>
        {place === null ? (
          <SetCity
            onClick={() => {
              setPicking(true);
            }}
          />
        ) : null}
      </div>
    );
  }

  const view = reading?.value ?? null;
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

  if (!reading || !view || !hour) {
    return (
      <div className="kd-weather" data-size={size} data-quiet="">
        {city("map-pin", 16)}
        <span className="kd-weather-wait kd-w-label" role="status">
          {noWeather(reading)}
        </span>
      </div>
    );
  }

  const { icon, words } = sky(hour.symbol);
  const old = stale(reading, now);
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
          {old ? (
            <span className="kd-w-caption kd-weather-old">{old}</span>
          ) : (
            <span className="kd-w-label kd-weather-hl">{highLow}</span>
          )}
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kd-weather" data-size="M">
        <span className="kd-weather-head">
          {city("map-pin", 16)}
          {old && <span className="kd-w-caption kd-weather-old">{old}</span>}
        </span>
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
  const rain = rainFact(hour, day, calendar.locale);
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
          {typeof hour.feels === "number" && (
            <span>
              <Icon
                name={fahrenheit ? "temperature" : "temperature-celsius"}
                size={16}
              />
              {`Feels ${degrees(hour.feels, fahrenheit)}`}
            </span>
          )}
          <span>
            <Icon name="sun" size={16} />
            {highLow}
          </span>
          {rain !== null && (
            <span>
              <Icon name="drop" size={16} />
              {rain}
            </span>
          )}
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
        <span className="kd-weather-old">{old}</span>
        <span>Weather: MET Norway</span>
      </span>
    </div>
  );
}
