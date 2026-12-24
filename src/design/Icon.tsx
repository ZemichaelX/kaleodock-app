import { ICONS } from "./icons";
import type { IconFiles, IconMark, IconName } from "./icons";
import "./icon.css";

/** The icons loaded so far, by name: the start-up script's, then those that come with code loaded later. */
const loaded = new Map<string, IconFiles>(Object.entries(ICONS));

/** Adds the icons, or more sizes of them, of a part of the app that is loaded later (allIcons.ts, onlineIcons.ts). */
export function addIcons(icons: Readonly<Record<string, IconFiles>>): void {
  for (const [name, files] of Object.entries(icons)) loaded.set(name, { ...loaded.get(name), ...files });
}

/** The sizes the app draws icons at, in CSS px. */
export type IconSize = 12 | 13 | 14 | 16 | 18 | 20 | 24;

interface IconProps {
  name: IconName;
  size?: IconSize;
  /** A state colour for the whole icon (battery low and critical). */
  tone?: "warn" | "down";
  className?: string;
}

/**
 * The file an icon is drawn from at `size`: the size itself, or the next
 * file up (12 to 14 from 16, 18 from 20), or the largest there is.
 */
export function fileFor(name: IconName, size: IconSize): { file: 16 | 20 | 24; marks: readonly IconMark[] } {
  const files: Partial<IconFiles> = loaded.get(name) ?? {};
  const order: readonly (16 | 20 | 24)[] = [16, 20, 24];
  const fit = order.find((file) => file >= size && files[file]) ?? [...order].reverse().find((file) => files[file]);
  const marks = fit ? files[fit] : undefined;
  if (!fit || !marks) return { file: 16, marks: [] };
  return { file: fit, marks };
}

/**
 * A Kitset icon (design/kitset), drawn inline in `currentColor` so it takes
 * the icon colour of where it sits. Strokes keep their on-screen width at
 * every size: a file drawn smaller than its own size gets a wider
 * `stroke-width` (README, "Sizes below 16 and at 18"), dots included.
 * The twotone light layer is drawn at opacity 0.5, in the same ink.
 */
export function Icon({ name, size = 20, tone, className }: IconProps) {
  const { file, marks } = fileFor(name, size);
  const scale = file / size;
  return (
    <svg
      className={className ? `kd-icon ${className}` : "kd-icon"}
      data-icon={name}
      data-tone={tone}
      width={size}
      height={size}
      viewBox={`0 0 ${String(file)} ${String(file)}`}
      fill="none"
      aria-hidden="true"
      focusable="false"
    >
      {marks.map(([d, width, light, evenodd]) =>
        width > 0 ? (
          <path
            key={d}
            d={d}
            stroke="currentColor"
            strokeWidth={Math.round(width * scale * 1000) / 1000}
            strokeLinecap="round"
            strokeLinejoin="round"
            opacity={light ? 0.5 : undefined}
          />
        ) : (
          <path
            key={d}
            d={d}
            fill="currentColor"
            fillRule={evenodd ? "evenodd" : undefined}
            opacity={light ? 0.5 : undefined}
          />
        ),
      )}
    </svg>
  );
}

/** The icon as an image of its own at 16 px: a CSS mask, for a page that draws an icon another page names (src/menu). */
export function iconImage(name: IconName): string {
  const { file, marks } = fileFor(name, 16);
  const paths = marks.map(([d, width, light, evenodd]) => {
    const ink = width > 0 ? `stroke="currentColor" stroke-width="${String((width * file) / 16)}" stroke-linecap="round" stroke-linejoin="round"` : `fill="currentColor"${evenodd ? ' fill-rule="evenodd"' : ""}`;
    return `<path d="${d}" ${ink}${light ? ' opacity="0.5"' : ""}/>`;
  });
  const size = String(file);
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" fill="none">${paths.join("")}</svg>`)}`;
}
