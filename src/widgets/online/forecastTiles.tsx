import { useMemo } from "react";
import { useWeather } from "../WeatherWidget";
import { current, degrees, hourFormatter, sky, today, upcoming } from "../weather";
import { compass, level, pace, paceUnit } from "./forecast";
import { Figure, TileIcon, labelled } from "./tile";
import { NO_PLACE, usePlace } from "./usePlace";
import type { PlaceNow } from "./usePlace";
import { told } from "./words";
import { useMinute } from "../useMinute";
import type { TileProps } from "./tile";

/** The forecast for the tile's city, picked on its desktop widget. */
function useTile({ id, core, now: fixed }: TileProps) {
  const [place] = usePlace(id, core.weather.search);
  const reading = useWeather(core.weather, place);
  const now = useMinute(fixed);
  const view = reading?.value ?? null;
  return { place, view, now, hour: view && current(view, now), say: place === null ? NO_PLACE : told(reading, now) };
}

/** "Wind in Nairobi", or "Wind" before there is a city. */
const at = (what: string, word: string, place: PlaceNow) => (place ? `${what} ${word} ${place.name}` : what);

export function HourlyTile(props: TileProps) {
  const { place, view, now, say } = useTile(props);
  const { calendar, frame } = props;
  const time = useMemo(
    () => hourFormatter({ locale: calendar.locale, hour12: calendar.hour12 }),
    [calendar.locale, calendar.hour12],
  );
  const next = view && upcoming(view, now, 1)[0];
  const look = next && sky(next.symbol);
  const warmth = next && degrees(next.temperature ?? 0, view.fahrenheit);
  const when = next && time(new Date(next.timeMs ?? 0));
  return frame({
    label: labelled(warmth && place ? `${place.name} at ${when ?? ""}, ${warmth}, ${look?.words ?? ""}` : at("Hourly forecast", "for", place), say),
    children: (
      <>
        <TileIcon name={look ? look.icon : "cloud"} />
        <Figure value={warmth?.replace("°", "")} tail="°" unit={when ?? ""} say={say} />
      </>
    ),
  });
}

export function DaysTile(props: TileProps) {
  const { place, view, now, say } = useTile(props);
  const day = view && today(view, now);
  const look = day && sky(day.symbol);
  const high = day && degrees(day.max, view.fahrenheit);
  const low = day && degrees(day.min, view.fahrenheit);
  return props.frame({
    label: labelled(high && low && place ? `${place.name} today, high ${high}, low ${low}` : at("5-day forecast", "for", place), say),
    children: (
      <>
        <TileIcon name={look ? look.icon : "cloud"} />
        <Figure value={high?.replace("°", "")} tail="°" unit={low ?? ""} say={say} />
      </>
    ),
  });
}

export function UvTile(props: TileProps) {
  const { place, hour, say } = useTile(props);
  const uv = typeof hour?.uv === "number" ? hour.uv : null;
  const index = uv === null ? "" : String(Math.round(uv));
  return props.frame({
    label: labelled(uv === null ? at("UV index", "in", place) : `${at("UV index", "in", place)}, ${index}, ${level(uv).word.toLowerCase()}`, say),
    children: (
      <>
        <TileIcon name="sun" />
        <Figure value={uv === null ? null : `UV ${index}`} say={say} />
      </>
    ),
  });
}

export function WindTile(props: TileProps) {
  const { place, view, hour, say } = useTile(props);
  const wind = typeof hour?.wind === "number" ? hour.wind : null;
  const mph = view?.mph ?? false;
  const speed = wind === null ? 0 : pace(wind, mph);
  const point = speed > 0 && typeof hour?.windFrom === "number" ? compass(hour.windFrom) : null;
  const said = `${String(speed)} ${paceUnit(mph)}`;
  return props.frame({
    label: labelled(
      wind === null ? at("Wind", "in", place) : `${at("Wind", "in", place)}, ${said}${point ? ` from the ${point.long}` : ""}`,
      say,
    ),
    children: (
      <>
        <TileIcon name="wind" />
        <Figure value={wind === null ? null : said} unit={point?.short ?? ""} say={say} />
      </>
    ),
  });
}
