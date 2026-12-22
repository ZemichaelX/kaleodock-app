import { useState } from "react";
import type { LocalCore } from "./core";
import type { Picks } from "./picks";
import { canPick, pickColour, pickStore, picked } from "./picks";
import { useStore } from "./store";
import { useCopiedText } from "./useCopied";

/** The picks, and `pick`: the next click anywhere on the screen is the new one, copied at once. */
export function usePicks(copyText: LocalCore["copyText"], takeKeyboard: (() => void) | undefined, fixed: Picks | undefined) {
  const [all, set] = useStore(pickStore, 0, fixed);
  const [copied, copy] = useCopiedText(copyText);
  const [typing, setTyping] = useState(false);
  const pick = () => {
    if (!canPick()) {
      setTyping(true);
      return;
    }
    // Escape leaves the eyedropper.
    takeKeyboard?.();
    void pickColour().then((hex) => {
      if (hex === null) return;
      set((was, at) => picked(was, hex, at));
      copy(hex);
    });
  };
  return { all, set, copied, copy, pick, typing, setTyping };
}
