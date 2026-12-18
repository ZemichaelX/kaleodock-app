import { useEffect, useState } from "react";
import type { Viewport } from "./glassLayout";

const now = (): Viewport => ({ width: window.innerWidth, height: window.innerHeight });

/** The page's size in CSS pixels, kept current as the window is resized. */
export function useViewport(): Viewport {
  const [size, setSize] = useState(now);
  useEffect(() => {
    const update = () => {
      const next = now();
      setSize((was) => (was.width === next.width && was.height === next.height ? was : next));
    };
    window.addEventListener("resize", update);
    update();
    return () => {
      window.removeEventListener("resize", update);
    };
  }, []);
  return size;
}
