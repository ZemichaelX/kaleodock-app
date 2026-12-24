import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";

/** Claude Code's own mark, as in Figma (Logo/Claude Code). It says whose numbers these are. */
const CLAUDE =
  "M20.998 10.949H24v3.102h-3v3.028h-1.487V20H18v-2.921h-1.487V20H15v-2.921H9V20H7.488v-2.921H6V20H4.487v-2.921H3V14.05H0v-3.1h3V5h17.998zM6 10.949h1.488V8.102H6zm10.51 0H18V8.102h-1.49z";

export type GlyphName = IconName | "claude-code";
export type GlyphSize = 12 | 16 | 20 | 24;

/** A Kitset icon for a local widget, from the app's own set (design/Icon.tsx). */
export function Glyph({ name, size = 16, className }: { name: GlyphName; size?: GlyphSize; className?: string }) {
  if (name !== "claude-code") return <Icon name={name} size={size} {...(className && { className })} />;
  return (
    <svg className={className ? `kd-icon ${className}` : "kd-icon"} width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path fill="var(--kd-brand-claude)" fillRule="evenodd" clipRule="evenodd" d={CLAUDE} />
    </svg>
  );
}
