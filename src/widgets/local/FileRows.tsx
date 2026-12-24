import type { ReactNode } from "react";
import type { FileEntry } from "./core";
import { iconOf } from "./files";
import { Glyph } from "./Glyph";

interface FileRowProps {
  file: FileEntry;
  name: string;
  words: string;
  /** Comes after a comma and is never cut: the time. */
  rest?: string;
  /** The icon in a tile of its own (Figma 212:434), or bare (327:34814). */
  tile?: boolean;
  /** What a press does, for Narrator: "Open". */
  does?: string;
  onPress: () => void;
  children?: ReactNode;
}

/** A file: its icon, its name and a line under it. */
export function FileRow({ file, name, words, rest, tile, does = "Open", onPress, children }: FileRowProps) {
  const said = rest === undefined ? words : `${words}, ${rest}`;
  return (
    <li className="kl-file" aria-label={`${name}, ${said}`} data-tile={tile ? "" : undefined} data-gone={file.gone ? "" : undefined}>
      <button type="button" className="kl-plain" aria-label={`${does} ${name}. ${said}`} title={file.name} disabled={file.gone} onClick={onPress}>
        {tile ? (
          <span className="kl-file-tile">
            <Glyph name={iconOf(file)} />
          </span>
        ) : (
          <Glyph name={iconOf(file)} />
        )}
        <span className="kl-stack kl-gap-0">
          <span className={`${tile ? "kd-w-title" : "kd-w-label"} kl-ink kl-cut`}>{name}</span>
          <span className="kd-w-caption kl-ago kl-most">
            <span className="kl-cut">{rest === undefined ? words : `${words},`}</span>
            {rest === undefined ? null : <span>{` ${rest}`}</span>}
          </span>
        </span>
      </button>
      {children}
    </li>
  );
}
