import { useCallback, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Picker } from "./Picker";
import type { Choice } from "./Picker";
import { ChipButton, Head, TextButton } from "./parts";
import { wordsWidth } from "./figure";
import { MOST_CITIES, worldStore } from "./places";
import type { CitySearch, Spot } from "./spots";
import { useSpots } from "./spots";
import { useStore } from "./store";
import { sunOn } from "./sun";
import { useTick } from "./ticker";
import type { TimeParts } from "./when";
import { halfFirst, timeParts } from "./when";
import type { ZonePlace, ZoneTime } from "./zones";
import { aheadText, homePlace, searchPlaces, timeFormatter, weekdayFormatter, zoneTime } from "./zones";
import { homeZone } from "../../zone/dates";

/** M's three dials. */
const DIALS = 3;

const DAY_MINUTES = 1440;

/** Sunrise and sunset there as minutes of its own day, or null when they aren't known or the sun does neither. */
export function lightThere(spot: Spot | undefined, there: ZoneTime, now: number): { rise: number; set: number } | null {
  if (!spot) return null;
  const midnight = now - there.minutes * 60_000 - (now % 60_000);
  const sun = sunOn(midnight + 12 * 3_600_000, spot.latitude, spot.longitude);
  if (sun.kind !== "day") return null;
  const minute = (ms: number) => Math.min(DAY_MINUTES, Math.max(0, (ms - midnight) / 60_000));
  return { rise: minute(sun.rise), set: minute(sun.set) };
}

/** Bulgarian writes "7:58 ч. pm"; S has no room for the word. */
const HOUR_WORD = /\s\P{Nd}+$/u;

/** S's time of a city: the half of the day is small, or "Los Angeles" has no room beside it. One wider than "PM" takes room from the figures. */
function CityTime(time: TimeParts) {
  const half = time.half === "" ? null : <span className="kd-w-caption">{time.half}</span>;
  const wide = time.half.length > 1 && !/^[ap]m$/i.test(time.half);
  const first = halfFirst(time);
  return (
    <span className="kl-time">
      {first ? half : null}
      <span className={wide ? "kd-w-display-s kl-city-small" : "kd-w-display-s"}>{time.clock.replace(HOUR_WORD, "")}</span>
      {first ? null : half}
    </span>
  );
}

/** M's dial (Figma 169:1909): 12 ticks and two hands, 56 px; darker at night. */
function Dial({ minutes, night }: { minutes: number; night: boolean }) {
  const hand = (angle: number, tip: number, tail: number, width: number) => (
    <line x1={0} y1={tail} x2={0} y2={-tip} strokeWidth={width} transform={`rotate(${String(angle)})`} />
  );
  return (
    <svg className="kl-dial" data-night={night ? "" : undefined} width={56} height={56} viewBox="-28 -28 56 56" aria-hidden="true">
      <circle r={28} />
      <g className="kl-dial-ticks">
        {Array.from({ length: 12 }, (_, at) => (
          <line
            key={at}
            data-quarter={at % 3 === 0 ? "" : undefined}
            x1={0}
            y1={-24.6}
            x2={0}
            y2={at % 3 === 0 ? -19.8 : -21.6}
            transform={`rotate(${String(at * 30)})`}
          />
        ))}
      </g>
      <g className="kl-dial-hands">
        {hand((minutes % 720) / 2, 14, 2.8, 2.5)}
        {hand((minutes % 60) * 6, 20.7, 2.8, 2)}
      </g>
      <circle className="kl-dial-hub" r={2} />
    </svg>
  );
}

interface WorldClockProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  search: CitySearch;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  places?: readonly ZonePlace[];
  home?: ZonePlace;
  now?: number;
}

/**
 * World clock (Figma 169:2892): S lists four times, M shows three on dials,
 * L adds each city's daylight. Press a city to change it. Times come from
 * the PC's own time zones, and nothing goes online.
 */
export function WorldClockWidget({ id, size, calendar, search, takeKeyboard, places: fixed, home: fixedHome, now: fixedNow }: WorldClockProps) {
  const [places, set] = useStore(worldStore, id, fixed);
  const [picking, setPicking] = useState<number | null>(null);
  const now = useTick("minute", fixedNow);
  const { locale, hour12 } = calendar;
  const here = fixedHome ?? homePlace();
  const homeIs = here?.zone ?? homeZone();
  const formats = useMemo(
    () => new Map(places.map(({ zone }) => [zone, { time: timeFormatter(locale, hour12, zone), day: weekdayFormatter(locale, zone) }])),
    [places, locale, hour12],
  );
  const shown = size === "M" ? places.slice(0, DIALS) : places;
  const names = useMemo(() => (size === "S" ? [] : places.map((place) => place.name)), [size, places]);
  const spots = useSpots(names, search);
  const find = useCallback(
    (query: string): Promise<Choice<ZonePlace>[]> =>
      Promise.resolve(
        searchPlaces(query, 6).map((place) => ({
          key: `${place.name} ${place.zone}`,
          name: place.name,
          detail: timeFormatter(locale, hour12, place.zone)(Date.now()),
          value: place,
        })),
      ),
    [locale, hour12],
  );

  if (picking !== null) {
    const done = () => {
      setPicking(null);
    };
    return (
      <div className="kl" data-size={size}>
        <Picker
          placeholder="Search for a city"
          room={size === "S" ? 2 : size === "M" ? 2 : 7}
          search={find}
          takeKeyboard={takeKeyboard}
          onPick={(place) => {
            set((was) => (picking < was.length ? was.map((one, at) => (at === picking ? place : one)) : [...was, place]));
            done();
          }}
          onCancel={done}
        >
          {picking < places.length && places.length > 1 ? (
            <button
              type="button"
              className="kd-wbtn kd-w-title kl-small"
              onClick={() => {
                set((was) => was.filter((_, at) => at !== picking));
                done();
              }}
            >
              Remove
            </button>
          ) : null}
        </Picker>
      </div>
    );
  }

  const homeTime = timeFormatter(locale, hour12, homeIs)(now);
  const cities = shown.map((place, at) => {
    const there = zoneTime(place.zone, homeIs, now);
    const light = lightThere(spots.get(place.name), there, now);
    return {
      place,
      at,
      there,
      light,
      // Without the sun's own times, night is 18:00 to 6:00.
      night: there.minutes < (light?.rise ?? 360) || there.minutes >= (light?.set ?? 1080),
      time: formats.get(place.zone)?.time(now) ?? "",
      day: formats.get(place.zone)?.day(now) ?? "",
    };
  });
  const open = (at: number) => () => {
    setPicking(at);
  };
  const room = places.length < (size === "M" ? DIALS : MOST_CITIES);
  const add = room ? (
    <TextButton icon="add" onClick={open(places.length)}>
      Add city
    </TextButton>
  ) : null;

  if (size === "S") {
    const today = `${weekdayFormatter(locale, homeIs)(now)} ${homeTime}`;
    return (
      <div className="kl" data-size="S">
        <Head icon="globe-clock" title="World clock">
          {room ? <ChipButton icon="add" label="Add a city" onClick={open(places.length)} /> : null}
        </Head>
        <span className="kl-body kl-gap-4">
          {cities.map(({ place, at, time }) => (
            <button key={at} type="button" className="kl-plain kl-between" aria-label={`${place.name}, ${time}. Change city`} onClick={open(at)}>
              <span className="kd-w-label kl-cut">{place.name}</span>
              <CityTime {...timeParts(calendar, now, place.zone)} />
            </button>
          ))}
        </span>
        <span className="kd-w-caption kl-here">
          <span className="kl-cut">{wordsWidth(`${here?.name ?? ""}, ${today}`, 11) > 139 ? "Here" : (here?.name ?? "Here")}</span>
          <span>{`, ${today}`}</span>
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl kl-world-m" data-size="M">
        <Head icon="globe-clock" title="World clock" />
        <span className="kl-dials">
          {cities.map(({ place, at, there, night, time, day }) => (
            <button key={at} type="button" className="kl-plain kl-dial-city" aria-label={`${place.name}, ${time}, ${day}. Change city`} onClick={open(at)}>
              <Dial minutes={there.minutes} night={night} />
              <span className="kd-w-title kl-cut">{place.name}</span>
              <span className="kd-w-label">{`${time}, ${day}`}</span>
            </button>
          ))}
          {add ? <span className="kl-dial-city">{add}</span> : null}
        </span>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <Head icon="globe-clock" title="World clock">
        <span className="kd-w-label">{here ? `${here.name} ${homeTime}` : homeTime}</span>
      </Head>
      <span className="kl-body">
        {cities.map(({ place, at, there, light, time, day }) => (
          <button key={at} type="button" className="kl-plain kl-world-row" aria-label={`${place.name}, ${time}, ${day}, ${aheadText(there.ahead)}. Change city`} onClick={open(at)}>
            <span className="kl-between">
              <span className="kl-stack kl-gap-0">
                <span className="kd-w-title kl-cut">{place.name}</span>
                <span className="kd-w-caption">{`${day}, ${aheadText(there.ahead)}`}</span>
              </span>
              <span className="kd-w-display-s">{time}</span>
            </span>
            <span className="kl-day" aria-hidden="true">
              {light ? (
                <span
                  className="kl-day-light"
                  style={{ "--kl-from": light.rise / DAY_MINUTES, "--kl-to": light.set / DAY_MINUTES } as CSSProperties}
                />
              ) : null}
              <span className="kl-day-now" style={{ "--kl-at": there.minutes / DAY_MINUTES } as CSSProperties} />
            </span>
          </button>
        ))}
        {add}
      </span>
    </div>
  );
}
