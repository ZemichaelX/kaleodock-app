import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import { shortTimeFormatter } from "../../tray/clock";
import { useWeather } from "../WeatherWidget";
import { current, degrees, sky, today, upcoming } from "../weather";
import { usePlace } from "./ForecastFrame";
import { compass, level, pace, paceUnit } from "./forecast";
import { Figure } from "./tiles";
import type { TileProps } from "./tiles";

/** The forecast for the tile's city, picked on its desktop widget. */
function useTile({ id, core, now: fixed }: TileProps) {
  const [place] = usePlace(id);
  const reading = useWeather(core.weather, place, undefined);
  const view = reading?.view ?? null;
  const now = fixed ?? reading?.at ?? 0;
  return { place, view, now, hour: view && current(view, now) };
}

export function HourlyTile(props: TileProps) {
  const { place, view, now } = useTile(props);
  const { calendar, frame } = props;
  const time = useMemo(
    () => shortTimeFormatter({ locale: calendar.locale, hour12: calendar.hour12, seconds: false }),
    [calendar.locale, calendar.hour12],
  );
  const next = view && upcoming(view, now, 1)[0];
  const look = next && sky(next.symbol);
  const warmth = next && degrees(next.temperature ?? 0, view.fahrenheit);
  const when = next && time(new Date(next.timeMs ?? 0));
  return frame({
    label: warmth ? `${place.name} at ${when ?? ""}, ${warmth}, ${look?.words ?? ""}` : `Hourly forecast for ${place.name}`,
    children: (
      <>
        <Icon name={look ? look.icon : "cloud"} size={20} />
        {warmth && when && <Figure value={warmth} unit={when} />}
      </>
    ),
  });
}

export function DaysTile(props: TileProps) {
  const { place, view, now } = useTile(props);
  const day = view && today(view, now);
  const look = day && sky(day.symbol);
  const high = day && degrees(day.max, view.fahrenheit);
  const low = day && degrees(day.min, view.fahrenheit);
  return props.frame({
    label: high && low ? `${place.name} today, high ${high}, low ${low}` : `5-day forecast for ${place.name}`,
    children: (
      <>
        <Icon name={look ? look.icon : "cloud"} size={20} />
        {high && low && <Figure value={high} unit={low} />}
      </>
    ),
  });
}

export function UvTile(props: TileProps) {
  const { place, hour } = useTile(props);
  const uv = typeof hour?.uv === "number" ? hour.uv : null;
  const index = uv === null ? "" : String(Math.round(uv));
  return props.frame({
    label: uv === null ? `UV index in ${place.name}` : `UV index in ${place.name}, ${index}, ${level(uv).word.toLowerCase()}`,
    children: (
      <>
        <Icon name="sun" size={20} />
        {uv !== null && <Figure value={`UV ${index}`} />}
      </>
    ),
  });
}

export function WindTile(props: TileProps) {
  const { place, view, hour } = useTile(props);
  const wind = typeof hour?.wind === "number" ? hour.wind : null;
  const mph = view?.mph ?? false;
  const speed = wind === null ? 0 : pace(wind, mph);
  const point = speed > 0 && typeof hour?.windFrom === "number" ? compass(hour.windFrom) : null;
  const said = `${String(speed)} ${paceUnit(mph)}`;
  return props.frame({
    label:
      wind === null
        ? `Wind in ${place.name}`
        : `Wind in ${place.name}, ${said}${point ? ` from the ${point.long}` : ""}`,
    children: (
      <>
        <Icon name="wind" size={20} />
        {wind !== null && (point ? <Figure value={said} unit={point.short} /> : <Figure value={said} />)}
      </>
    ),
  });
}
