import type { CSSProperties } from "react";
import { guardOf } from "../glass/place";
import type { GlassLook } from "../ipc/core";

/**
 * The attributes that give a popup its look: the tone the core picked from
 * what is behind it (tokens.css `[data-tone]`), and as much of glass/guard
 * as its texts need there (glass.css `[data-guarded]`), or help right behind
 * them (legible.css). Set on the popup's
 * root, with any `style` of its own.
 */
export function lookAttributes({ dark, guard, help = 0 }: Omit<GlassLook, "help"> & { help?: number }, style: CSSProperties = {}) {
  return {
    "data-tone": dark ? "dark" : "light",
    "data-guarded": guard > 0 ? "" : undefined,
    "data-help": help > 0 ? "" : undefined,
    style: { ...style, ...guardOf({ guard, help }) },
  } as const;
}
