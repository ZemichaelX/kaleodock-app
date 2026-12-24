import type { CSSProperties } from "react";
import type { GlassLook } from "../ipc/core";

/**
 * The attributes that give a popup its look: the tone the core picked from
 * what is behind it (tokens.css `[data-tone]`), and as much of glass/guard
 * as its texts need there (glass.css `[data-guarded]`). Set on the popup's
 * root, with any `style` of its own.
 */
export function lookAttributes({ dark, guard }: GlassLook, style: CSSProperties = {}) {
  return {
    "data-tone": dark ? "dark" : "light",
    "data-guarded": guard > 0 ? "" : undefined,
    style: { ...style, ...(guard > 0 && ({ "--kd-guard": `${String(guard)}%` } as CSSProperties)) },
  } as const;
}
