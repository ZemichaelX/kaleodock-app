import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import { shortTimeFormatter } from "../../tray/clock";
import { useWeather } from "../WeatherWidget";
import { current, degrees, sky, today, upcoming } from "../weather";
import { compass, level, pace, paceUnit } from "./forecast";
import { Figure, labelled } from "./tile";
import { usePlace } from "./usePlace";
import { told } from "./words";
import { useMinute } from "../useMinute";
import type { TileProps } from "./tile";

/** The forecast for the tile's city, picked on its desktop widget. */
function useTile({ id, core, now: fixed }: TileProps) {
  const [place] = usePlace(id);
  const reading = useWeather(core.weather, place);
  const now = useMinute(fixed);
  const view = reading?.value ?? null;
  return { place, view, now, hour: view && current(view, now), say: told(reading, now) };
}

export function HourlyTile(props: TileProps) {
  const { place, view, now, say } = useTile(props);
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
    label: labelled(warmth ? `${place.name} at ${when ?? ""}, ${warmth}, ${look?.words ?? ""}` : `Hourly forecast for ${place.name}`, say),
    children: (
      <>
        <Icon name={look ? look.icon : "cloud"} size={20} />
        <Figure value={warmth} unit={when ?? ""} say={say} />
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
    label: labelled(high && low ? `${place.name} today, high ${high}, low ${low}` : `5-day forecast for ${place.name}`, say),
    children: (
      <>
        <Icon name={look ? look.icon : "cloud"} size={20} />
        <Figure value={high} unit={low ?? ""} say={say} />
      </>
    ),
  });
}

export function UvTile(props: TileProps) {
  const { place, hour, say } = useTile(props);
  const uv = typeof hour?.uv === "number" ? hour.uv : null;
  const index = uv === null ? "" : String(Math.round(uv));
  return props.frame({
    label: labelled(uv === null ? `UV index in ${place.name}` : `UV index in ${place.name}, ${index}, ${level(uv).word.toLowerCase()}`, say),
    children: (
      <>
        <Icon name="sun" size={20} />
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
      wind === null ? `Wind in ${place.name}` : `Wind in ${place.name}, ${said}${point ? ` from the ${point.long}` : ""}`,
      say,
    ),
    children: (
      <>
        <Icon name="wind" size={20} />
        <Figure value={wind === null ? null : said} unit={point?.short ?? ""} say={say} />
      </>
    ),
  });
}
