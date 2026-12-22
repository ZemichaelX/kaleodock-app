import { useEffect, useState } from "react";

const SHOWN_MS = 2000;

/** Copies, and says so for two seconds. */
export function useCopied(copyText: (text: string) => Promise<void>): [copied: boolean, copy: (text: string) => void] {
  const [at, setAt] = useState<number | null>(null);
  useEffect(() => {
    if (at === null) return undefined;
    const timer = window.setTimeout(() => {
      setAt(null);
    }, SHOWN_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [at]);
  const copy = (text: string) => {
    void copyText(text).then(
      () => {
        setAt(Date.now());
      },
      () => {
        setAt(null);
      },
    );
  };
  return [at !== null, copy];
}
