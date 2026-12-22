import { useEffect, useState } from "react";

const SHOWN_MS = 2000;

/** Copies, and says so for two seconds. */
export function useCopied(copyText: (text: string) => Promise<void>): [copied: boolean, copy: (text: string) => void] {
  const [text, copy] = useCopiedText(copyText);
  return [text !== null, copy];
}

/** As useCopied, saying which text it was, for a list of them. */
export function useCopiedText(copyText: (text: string) => Promise<void>): [copied: string | null, copy: (text: string) => void] {
  const [last, setLast] = useState<{ text: string; at: number } | null>(null);
  useEffect(() => {
    if (last === null) return undefined;
    const timer = window.setTimeout(() => {
      setLast(null);
    }, SHOWN_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [last]);
  const copy = (text: string) => {
    void copyText(text).then(
      () => {
        setLast({ text, at: Date.now() });
      },
      () => {
        setLast(null);
      },
    );
  };
  return [last?.text ?? null, copy];
}
