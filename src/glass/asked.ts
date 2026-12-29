// Whether the user picked the tone by hand (KD-484): only then can it go
// against the wallpaper, and the help behind the texts is crisp panels. On
// Auto it stays the soft patch.
import { useSyncExternalStore } from "react";

/** What the page's root says it by (follow.ts). */
const ASKED = "data-asked";

const follow = (changed: () => void) => {
  const root = new MutationObserver(changed);
  root.observe(document.documentElement, { attributeFilter: [ASKED] });
  return () => {
    root.disconnect();
  };
};
const asked = () => document.documentElement.hasAttribute(ASKED);

export const useAsked = () => useSyncExternalStore(follow, asked);
