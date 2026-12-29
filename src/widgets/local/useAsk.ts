import { useEffect, useState } from "react";

/** How long a question waits for its second press. */
const WAITS = 4_000;

/** Something that is only done on a second press: which one is being asked about, for four seconds. */
export function useAsk<K>(fixed?: K): [asked: K | null, ask: (about: K | null) => void] {
  const [asked, setAsked] = useState<{ about: K } | null>(null);
  useEffect(() => {
    if (asked === null) return undefined;
    const timer = window.setTimeout(() => {
      setAsked(null);
    }, WAITS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [asked]);
  return [
    fixed ?? asked?.about ?? null,
    (about) => {
      setAsked(about === null ? null : { about });
    },
  ];
}
