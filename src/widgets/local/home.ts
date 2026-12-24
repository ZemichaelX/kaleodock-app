import type { CityView } from "../../ipc/bindings";
import type { Choice } from "./Picker";
import type { CitySearch, Spot } from "./spots";
import { useSpot } from "./spots";
import type { Store } from "./store";
import { useStore } from "./store";
import { homePlace } from "./zones";

/** Where the PC is, for sunrise and sunset: a city the user picked, else the one its time zone is named after. */
export interface Home extends Spot {
  name: string;
}

/** One for all the widgets that ask for it, so it isn't picked twice. */
export const homeStore: Store<Home | null> = {
  prefix: "kd.home",
  fresh: () => null,
  read: (value) => {
    if (typeof value !== "object" || value === null) return null;
    const { name, latitude, longitude } = value as Record<string, unknown>;
    return typeof name === "string" && typeof latitude === "number" && typeof longitude === "number" ? { name, latitude, longitude } : null;
  },
};

export interface HomeNow {
  name: string | null;
  spot: Spot | null;
  /** The time zone's city is being looked up. */
  looking: boolean;
  pick: (home: Home) => void;
}

/** The home city, read once from the app's own city list; `spot` is null until it is known. Not looked up with `wanted` false. */
export function useHome(search: CitySearch, fixed: Home | undefined, wanted = true): HomeNow {
  const [picked, set] = useStore(homeStore, 0, fixed);
  const zone = homePlace()?.name;
  const found = useSpot(wanted && picked === null ? (zone ?? null) : null, search);
  return {
    name: picked?.name ?? zone ?? null,
    spot: picked ?? found ?? null,
    looking: found === undefined,
    pick: (home) => {
      set(() => home);
    },
  };
}

/** Cities to pick a home from, for Picker. */
export async function homeChoices(query: string, search: CitySearch): Promise<Choice<Home>[]> {
  const cities = await search(query);
  return cities.flatMap(({ name, country, latitude, longitude }: CityView) =>
    latitude === null || longitude === null
      ? []
      : [{ key: `${name} ${country} ${String(latitude)}`, name, detail: country, value: { name, latitude, longitude } }],
  );
}
