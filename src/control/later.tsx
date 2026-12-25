import { useEffect, useState } from "react";
import type { ComponentType } from "react";

/**
 * A part of the page that is loaded the first time it is shown, and drawn
 * as soon as it is there. Not React's `lazy`: once a page has drawn a
 * `Suspense` fallback, React holds what comes after it back until 300 ms
 * have passed, so the first Notifications and the first Language panel
 * showed a third of a second late with their code long loaded (KD-334).
 */
export function later<Props extends object>(load: () => Promise<{ default: ComponentType<Props> }>) {
  let part: ComponentType<Props> | null = null;
  return function Later(props: Props) {
    const [Loaded, setLoaded] = useState<ComponentType<Props> | null>(() => part);
    const [failed, setFailed] = useState<{ why: unknown } | null>(null);
    useEffect(() => {
      if (part) return;
      let gone = false;
      load().then(
        (made) => {
          part = made.default;
          if (!gone) setLoaded(() => made.default);
        },
        (why: unknown) => {
          if (!gone) setFailed({ why });
        },
      );
      return () => {
        gone = true;
      };
    }, []);
    // As with `lazy`, the page's guard says it.
    if (failed) throw failed.why;
    return Loaded ? <Loaded {...props} /> : null;
  };
}
