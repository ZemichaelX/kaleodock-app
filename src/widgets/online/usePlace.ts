import { useCallback, useEffect, useMemo, useState } from "react";
import { useHome } from "../local/home";
import type { CitySearch } from "../local/spots";
import { NEW_YORK, PLACE_CHANGED, isPlace, loadPlace } from "../weather";
import type { Place } from "../weather";
import { sharedPlace } from "./forecast";
import { PREVIEW, load, save } from "./keep";
import type { Told } from "./words";

/** The library's previews keep Figma's own city: their figures are made up. */
const placeOf = (id: number): Place | null => (id === PREVIEW ? NEW_YORK : (load(id, isPlace) ?? loadPlace(id) ?? sharedPlace()));

/** A tile without a city: it is picked in the widget, as the dock has no field to type in. */
export const NO_PLACE: Told = { short: "No city yet", long: "set your city on the desktop widget", small: "None" };

/** A widget's city: null when nobody has said and the PC's time zone names none, undefined while that one is looked up. */
export type PlaceNow = Place | null | undefined;

/**
 * This widget's city: its own once picked; until then the one the user's
 * other weather widgets show, and with none the home city (home.ts), so
 * a widget just added shows the weather where its user is.
 */
export function usePlace(id: number, search: CitySearch, keep: (id: number, place: Place) => void = save): [PlaceNow, (place: Place) => void] {
  const [picked, setPicked] = useState(() => placeOf(id));
  useEffect(() => {
    const again = () => {
      const next = placeOf(id);
      // One that can't be read for a moment is still the one the user picked.
      setPicked((was) => (next === null || (was?.latitude === next.latitude && was.longitude === next.longitude) ? was : next));
    };
    window.addEventListener(PLACE_CHANGED, again);
    window.addEventListener("storage", again);
    return () => {
      window.removeEventListener(PLACE_CHANGED, again);
      window.removeEventListener("storage", again);
    };
  }, [id]);
  const { name, spot, looking } = useHome(search, undefined, picked === null);
  const latitude = spot?.latitude;
  const longitude = spot?.longitude;
  // The same object from one render to the next: a reading is asked for per place.
  const home = useMemo(
    () => (name === null || latitude === undefined || longitude === undefined ? null : { name, latitude, longitude }),
    [name, latitude, longitude],
  );
  const pick = useCallback(
    (next: Place) => {
      keep(id, next);
      setPicked(next);
      window.dispatchEvent(new Event(PLACE_CHANGED));
    },
    [id, keep],
  );
  return [picked ?? home ?? (looking ? undefined : null), pick];
}
