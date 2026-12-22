import { useCallback, useEffect, useState } from "react";
import { PLACE_CHANGED, isPlace } from "../weather";
import type { Place } from "../weather";
import { sharedPlace } from "./forecast";
import { load, save } from "./keep";

const placeOf = (id: number): Place => load(id, isPlace) ?? sharedPlace();

/** This widget's city: its own once picked, and until then the one the others show. */
export function usePlace(id: number): [Place, (place: Place) => void] {
  const [place, setPlace] = useState(() => placeOf(id));
  useEffect(() => {
    const again = () => {
      const next = placeOf(id);
      setPlace((was) => (was.latitude === next.latitude && was.longitude === next.longitude ? was : next));
    };
    window.addEventListener(PLACE_CHANGED, again);
    window.addEventListener("storage", again);
    return () => {
      window.removeEventListener(PLACE_CHANGED, again);
      window.removeEventListener("storage", again);
    };
  }, [id]);
  const pick = useCallback(
    (next: Place) => {
      save(id, next);
      setPlace(next);
      window.dispatchEvent(new Event(PLACE_CHANGED));
    },
    [id],
  );
  return [place, pick];
}
