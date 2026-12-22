import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";

export type GlyphName = IconName;
export type GlyphSize = 12 | 16 | 20 | 24;

/** A Kitset icon for a local widget, from the app's own set (design/Icon.tsx). */
export function Glyph({ name, size = 16 }: { name: GlyphName; size?: GlyphSize }) {
  return <Icon name={name} size={size} />;
}
