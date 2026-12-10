import { useEffect, useState } from "react";

const query = "(prefers-reduced-motion: reduce)";

/** Whether the user asked Windows for less motion (Animation effects off). */
export function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(
    () => window.matchMedia(query).matches,
  );
  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => {
      setReduced(media.matches);
    };
    media.addEventListener("change", update);
    return () => {
      media.removeEventListener("change", update);
    };
  }, []);
  return reduced;
}
