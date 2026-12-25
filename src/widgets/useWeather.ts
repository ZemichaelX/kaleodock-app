import { useMemo } from "react";
import type { CityView, WeatherView } from "../ipc/bindings";
import { useOnline } from "./online/core";
import type { Reading } from "./online/core";
import type { PlaceNow } from "./online/usePlace";

/** What the Weather widget asks of the core. */
export interface WeatherCore {
  read: (latitude: number, longitude: number) => Promise<Reading<WeatherView>>;
  /** Windows is back on the network. */
  backOnline: () => Promise<unknown>;
  search: (query: string) => Promise<CityView[]>;
  /** The widgets window takes the keyboard, so the search field gets the typing. */
  takeKeyboard: () => void;
}

/** The forecast for the place, asked for again when MET's answer runs out. */
export function useWeather(
  core: Pick<WeatherCore, "read" | "backOnline">,
  place: PlaceNow,
): Reading<WeatherView> | null {
  const read = useMemo(() => (place ? () => core.read(place.latitude, place.longitude) : null), [core, place]);
  return useOnline(read, core.backOnline);
}
