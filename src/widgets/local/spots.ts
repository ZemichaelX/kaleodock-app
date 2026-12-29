import { useWaits } from "../FirstWords";
import { useEffect, useState } from "react";
import type { CityView } from "../../ipc/bindings";
import { fold } from "../../language/fold";

/** Where a city is, for its sunrise and sunset. */
export interface Spot {
  latitude: number;
  longitude: number;
}

export type CitySearch = (query: string) => Promise<CityView[]>;

const found = new Map<string, Spot | null>();

/** The biggest city called `name` in the app's own list, or null. Asked once per city. */
export async function spotOf(name: string, search: CitySearch): Promise<Spot | null> {
  const had = found.get(name);
  if (had !== undefined) return had;
  const cities = await search(name);
  const city = cities.find((one) => fold(one.name) === fold(name)) ?? cities[0];
  const spot =
    city?.latitude != null && city.longitude != null ? { latitude: city.latitude, longitude: city.longitude } : null;
  found.set(name, spot);
  return spot;
}

/** Forgets what was looked up (tests). */
export function forgetSpots(): void {
  found.clear();
}

/** Where one city is: null for none, undefined while it is looked up. */
export function useSpot(name: string | null, search: CitySearch): Spot | null | undefined {
  const [read, setRead] = useState<{ name: string; spot: Spot | null } | null>(null);
  const waits = useWaits();
  useEffect(() => {
    if (name === null) return undefined;
    let live = true;
    void waits(spotOf(name, search)).then((spot) => {
      if (live) setRead({ name, spot });
    });
    return () => {
      live = false;
    };
  }, [name, search, waits]);
  if (name === null) return null;
  return read?.name === name ? read.spot : undefined;
}

/** Where each of `names` is, as far as it is known yet. `search` keeps its identity between renders. */
export function useSpots(names: readonly string[], search: CitySearch): ReadonlyMap<string, Spot> {
  const [spots, setSpots] = useState<ReadonlyMap<string, Spot>>(new Map());
  const waits = useWaits();
  const wanted = names.join("\n");
  useEffect(() => {
    let live = true;
    const list = wanted === "" ? [] : wanted.split("\n");
    void waits(Promise.all(list.map(async (name) => [name, await spotOf(name, search)] as const))).then((pairs) => {
      if (!live) return;
      setSpots(new Map(pairs.flatMap(([name, spot]) => (spot ? [[name, spot] as const] : []))));
    });
    return () => {
      live = false;
    };
  }, [wanted, search, waits]);
  return spots;
}
