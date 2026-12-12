import type { GlassLook } from "../ipc/core";

/**
 * The attributes that give a popup its look: the tone the core picked
 * from what is behind it (tokens.css `[data-tone]`), and glass/guard on a
 * mixed patch (glass.css `[data-guard]`). Set on the popup's root.
 */
export function lookAttributes(look: GlassLook) {
  return {
    "data-tone": look.dark ? "dark" : "light",
    "data-guard": look.guard || undefined,
  } as const;
}
