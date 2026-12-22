import { Icon } from "../../design/Icon";
import type { IconMark, IconName } from "../../design/icons";
import { ICONS } from "../../design/icons";
import { LOCAL_ICONS } from "./icons";
import type { LocalIconName } from "./icons";

export type GlyphName = IconName | LocalIconName;
export type GlyphSize = 12 | 16 | 20;

function localMarks(name: GlyphName, size: GlyphSize): { file: 16 | 20; marks: readonly IconMark[] } | null {
  if (!(name in LOCAL_ICONS)) return null;
  const files: Partial<Record<16 | 20, readonly IconMark[]>> = LOCAL_ICONS[name as LocalIconName];
  const wanted = size === 20 ? 20 : 16;
  const marks = files[wanted];
  return marks ? { file: wanted, marks } : null;
}

const inApp = (name: string): name is IconName => name in ICONS;

/**
 * A Kitset icon for a local widget: from this folder's set if it has the
 * size, else the app's own (design/Icon.tsx). Drawn the same way, with the
 * stroke keeping its width at every size.
 */
export function Glyph({ name, size = 16 }: { name: GlyphName; size?: GlyphSize }) {
  const own = localMarks(name, size);
  if (!own) return inApp(name) ? <Icon name={name} size={size} /> : null;
  const { file, marks } = own;
  return (
    <svg className="kd-icon" data-icon={name} width={size} height={size} viewBox={`0 0 ${String(file)} ${String(file)}`} fill="none" aria-hidden="true" focusable="false">
      {marks.map(([d, width, , evenodd]) =>
        width > 0 ? (
          <path key={d} d={d} stroke="currentColor" strokeWidth={Math.round(((width * file) / size) * 1000) / 1000} strokeLinecap="round" strokeLinejoin="round" />
        ) : (
          <path key={d} d={d} fill="currentColor" fillRule={evenodd ? "evenodd" : undefined} />
        ),
      )}
    </svg>
  );
}
