import { useState } from "react";
import type { LocalCore } from "./core";
import type { BadJson, GoodJson } from "./json";
import { readJson } from "./json";

/** The most text it checks. The app sends one character more when there is more. */
const MOST = 4_000_000;

export type Pasted = { text: string; json: GoodJson | BadJson } | "none" | "long" | null;

function read(text: string | null): Pasted {
  if (text !== null && text.length > MOST) return "long";
  const json = text === null ? null : readJson(text);
  return text === null || json === null ? "none" : { text, json };
}

/** What was on the clipboard when it was last asked for. Kept only while the widget shows it: copied text can be anything. */
export function useJson(pasteText: LocalCore["pasteText"], fixed: string | undefined): [Pasted, () => void] {
  const [pasted, setPasted] = useState<Pasted>(() => (fixed === undefined ? null : read(fixed)));
  const paste = () => {
    void pasteText?.().then(
      (text) => {
        setPasted(read(text));
      },
      () => {
        setPasted("none");
      },
    );
  };
  return [pasted, paste];
}
