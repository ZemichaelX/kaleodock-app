import { useCallback, useState } from "react";
import type { ReactNode } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Picker } from "./Picker";
import type { Choice } from "./Picker";
import { bestHour, daytime } from "./overlap";
import { Chip, Head, TextButton, Time, Well } from "./parts";
import type { Store } from "./store";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { HOUR, midnight, spanText, timeParts, timeText } from "./when";
import type { ZonePlace } from "./zones";
import { aheadText, homePlace, homeZone, known, searchPlaces, weekdayFormatter, zoneTime } from "./zones";

/** Beside home; the first is S's and the dock's. */
const MOST_ZONES = 2;

export const zonesStore: Store<readonly ZonePlace[]> = {
  prefix: "kd.zones",
  fresh: () => [
    { name: "Lisbon", zone: "Europe/Lisbon" },
    { name: "Tokyo", zone: "Asia/Tokyo" },
  ],
  read: (value) => {
    if (!Array.isArray(value)) return null;
    const places = value.filter((one: unknown): one is ZonePlace => {
      if (typeof one !== "object" || one === null) return false;
      const { name, zone } = one as Record<string, unknown>;
      return typeof name === "string" && typeof zone === "string" && known(zone);
    });
    return places.length > 0 ? places.slice(0, MOST_ZONES) : null;
  },
};

interface TimeZonesWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  takeKeyboard: () => void;
  /** For tests and the design shots. */
  places?: readonly ZonePlace[];
  home?: ZonePlace;
  now?: number;
}

/** The hours of the home day, shaded where it is 09:00 to 18:00 there, with the one it is now. */
function Hours({ zone, start, now }: { zone: string; start: number; now: number }) {
  return (
    <span className="kl-hours" aria-hidden="true">
      {Array.from({ length: 24 }, (_, hour) => {
        const at = start + hour * HOUR;
        const state = now >= at && now < at + HOUR ? "now" : daytime(zone, at) ? "work" : undefined;
        return <span key={hour} data-state={state} />;
      })}
    </span>
  );
}

/**
 * Time zones (Figma 303:33614): S is one place, M and L line its hours up
 * with home's and say when most of them are at work. Press a place to
 * change it. The PC's own time zones: nothing goes online.
 */
export function TimeZonesWidget({ id, size, calendar, takeKeyboard, places: fixed, home: fixedHome, now: fixedNow }: TimeZonesWidgetProps) {
  const [places, set] = useStore(zonesStore, id, fixed);
  const now = useTick("minute", fixedNow);
  const [picking, setPicking] = useState<number | null>(null);
  const { locale, hour12 } = calendar;
  const find = useCallback(
    (query: string): Promise<Choice<ZonePlace>[]> =>
      Promise.resolve(
        searchPlaces(query, 6).map((place) => ({
          key: `${place.name} ${place.zone}`,
          name: place.name,
          detail: timeText({ locale, hour12 }, Date.now(), place.zone),
          value: place,
        })),
      ),
    [locale, hour12],
  );
  const home = fixedHome ?? homePlace() ?? { name: "Here", zone: homeZone() };

  if (picking !== null) {
    const close = () => {
      setPicking(null);
    };
    return (
      <div className="kl" data-size={size}>
        <Picker
          placeholder="Search for a city"
          room={size === "L" ? 7 : 2}
          search={find}
          takeKeyboard={takeKeyboard}
          onPick={(place) => {
            set((was) => (picking < was.length ? was.map((one, at) => (at === picking ? place : one)) : [...was, place]));
            close();
          }}
          onCancel={close}
        >
          {picking < places.length && places.length > 1 ? (
            <button
              type="button"
              className="kd-wbtn kd-w-title kl-small"
              onClick={() => {
                set((was) => was.filter((_, at) => at !== picking));
                close();
              }}
            >
              Remove
            </button>
          ) : null}
        </Picker>
      </div>
    );
  }

  const ahead = (zone: string) => zoneTime(zone, home.zone, now).ahead;
  const at = (zone: string) => timeText(calendar, now, zone);
  const day = (zone: string) => weekdayFormatter(locale, zone)(now);
  const first = places[0];

  if (size === "S") {
    if (!first) return null;
    const minutes = ahead(first.zone);
    const away = minutes === 0 ? "same time" : `${spanText(Math.abs(minutes) * 60_000)} ${minutes > 0 ? "ahead" : "behind"}`;
    return (
      <div className="kl" data-size="S">
        <button type="button" className="kl-plain" aria-label={`${first.name}. Change city`} onClick={() => { setPicking(0); }}>
          <Head icon="globe" title={first.name} />
        </button>
        <Time {...timeParts(calendar, now, first.zone)} look="display-l" />
        <span className="kl-foot kd-w-label">{`${day(first.zone)}, ${away}`}</span>
      </div>
    );
  }

  const rows = [home, ...places];
  const best = bestHour(home.zone, rows.map((place) => place.zone), now);
  const callNow = best !== null && best.at <= now;
  const start = midnight(now);
  const row = (place: ZonePlace, index: number, children: ReactNode) =>
    // The PC's own zone is Windows' to set.
    index === 0 ? (
      <span key={index} className="kl-zone">
        {children}
      </span>
    ) : (
      <button key={index} type="button" className="kl-plain kl-zone" aria-label={`${place.name}, ${at(place.zone)}, ${aheadText(ahead(place.zone))}. Change city`} onClick={() => { setPicking(index - 1); }}>
        {children}
      </button>
    );
  const add =
    places.length < MOST_ZONES ? (
      <TextButton icon="add" onClick={() => { setPicking(places.length); }}>
        Add city
      </TextButton>
    ) : null;

  if (size === "M") {
    return (
      <div className="kl kl-zones-m" data-size="M" data-half={hour12 ? "" : undefined}>
        <Head icon="globe" title="Time zones">
          {best && best.zones.length > 1 ? <Chip icon="clock">{callNow ? "Good to call now" : `Good to call ${timeText(calendar, best.at)}`}</Chip> : null}
        </Head>
        <span className="kl-body">
          {rows.map((place, index) =>
            row(
              place,
              index,
              <>
                <span className="kd-w-label kl-cut">{place.name}</span>
                <Hours zone={place.zone} start={start} now={now} />
                <span className="kd-w-title kl-keep">{at(place.zone)}</span>
              </>,
            ),
          )}
          {add}
        </span>
      </div>
    );
  }

  return (
    <div className="kl kl-zones-l" data-size="L">
      <Head icon="globe" title="Time zones">
        <Chip icon="clock">{`Now, ${at(home.zone)}`}</Chip>
      </Head>
      <span className="kl-body">
        {rows.map((place, index) =>
          row(
            place,
            index,
            <>
              <span className="kl-between">
                <span className="kl-zone-name">
                  <span className="kd-w-title kl-cut">{place.name}</span>
                  <span className="kd-w-caption">{index === 0 ? "Home" : aheadText(ahead(place.zone))}</span>
                </span>
                <span className="kd-w-title kl-keep">{`${day(place.zone)} ${at(place.zone)}`}</span>
              </span>
              <Hours zone={place.zone} start={start} now={now} />
            </>,
          ),
        )}
        {add}
        <Well className="kl-overlap">
          <span className="kd-w-caption">Best overlap</span>
          <span className="kd-w-title kl-cut">
            {best && best.zones.length > 1
              ? `${callNow ? "Now" : weekdayFormatter(locale, home.zone)(best.at)} ${rows
                  .filter((place) => best.zones.includes(place.zone))
                  .map((place) => `${timeText(calendar, best.at, place.zone)} ${place.name}`)
                  .join(", ")}`
              : "No shared working hours"}
          </span>
        </Well>
      </span>
      <span className="kd-w-caption">{`Shaded hours are ${timeText(calendar, start + 9 * HOUR)} to ${timeText(calendar, start + 18 * HOUR)} local.`}</span>
    </div>
  );
}
