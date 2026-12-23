import { Icon } from "../design/Icon";
import type { IconMark, IconName } from "../design/icons";
import { SHELF_ICONS, type ShelfIconName } from "./icons";
import type { ShelfGlyph } from "./types";

type Name = IconName | ShelfIconName;

/**
 * A Kitset icon for the File shelf: from this folder's set if it has the
 * size, else the app's own (design/Icon.tsx). Drawn the same way, with
 * the stroke keeping its width at every size.
 */
export function ShelfIcon({ name, size = 16 }: { name: Name; size?: 16 | 20 }) {
  const files: Partial<Record<16 | 20, readonly IconMark[]>> | undefined =
    name in SHELF_ICONS ? SHELF_ICONS[name as ShelfIconName] : undefined;
  const marks = files?.[size] ?? files?.[16];
  if (!files || !marks) return <Icon name={name as IconName} size={size} />;
  const file = files[size] ? size : 16;
  return (
    <svg
      className="kd-icon"
      data-icon={name}
      width={size}
      height={size}
      viewBox={`0 0 ${String(file)} ${String(file)}`}
      fill="none"
      aria-hidden="true"
      focusable="false"
    >
      {marks.map(([d, width, , evenodd]) =>
        width > 0 ? (
          <path
            key={d}
            d={d}
            stroke="currentColor"
            strokeWidth={Math.round(((width * file) / size) * 1000) / 1000}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        ) : (
          <path key={d} d={d} fill="currentColor" fillRule={evenodd ? "evenodd" : undefined} />
        ),
      )}
    </svg>
  );
}

/** The Kitset icon that stands for each kind of file. */
export const GLYPH_ICON: Record<ShelfGlyph, Name> = {
  file: "file",
  text: "file-text",
  zip: "file-zip",
  image: "image",
  folder: "folder",
  missing: "file-remove",
};
