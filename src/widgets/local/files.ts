// The user's own files, for Downloads, Screenshots, Screenshot, Pinned
// files, Recent files and their tiles.
import { useEffect, useState } from "react";
import type { GlyphName } from "./Glyph";
import type { FileEntry, FilePart, Files, LocalCore, Shot } from "./core";
import { MINUTE, dayMonth, daysBetween, timeText, weekday } from "./when";
import { useReading } from "../useReading";

type Core = Pick<LocalCore, "files">;
type Clock = Parameters<typeof timeText>[0];
type List = "downloads" | "screenshots" | "pinned" | "recent";

const nothing = () => Promise.resolve(null);
const either = (a: boolean, b: boolean): boolean => a || b;

/** One of the lists; `count` asks for the size of the whole folder too. */
export const useFiles = (core: Core, list: List, fixed: Files | undefined, count = false): Files | null =>
  useReading<boolean, Files>(core.files?.[list] ?? nothing, count, either, fixed);

const KINDS: Readonly<Record<string, GlyphName>> = Object.fromEntries(
  (
    [
      ["image", "png jpg jpeg jxr gif bmp webp heic heif tif tiff svg avif"],
      ["table", "xls xlsx xlsm csv ods numbers"],
      ["package", "zip 7z rar gz tar iso exe msi msix"],
      ["video", "mp4 mov mkv avi wmv webm m4v"],
      ["music", "mp3 wav flac m4a aac ogg wma"],
    ] as const
  ).flatMap(([icon, ends]) => ends.split(" ").map((end) => [end, icon])),
);

const endOf = (name: string): string => /\.([^.\s]+)$/.exec(name)?.[1]?.toLowerCase() ?? "";

export const iconOf = ({ name, folder }: Pick<FileEntry, "name" | "folder">): GlyphName => (folder ? "folder-open" : (KINDS[endOf(name)] ?? "file"));

/** Without its ending, where there is no room for it. */
export const bareName = ({ name, folder }: Pick<FileEntry, "name" | "folder">): string => (folder ? name : name.replace(/(.)\.[^.\s]+$/, "$1"));

/** "340 KB", "2.4 MB", "14.2 GB". */
export function sizeText(locale: string, bytes: number): string {
  const [size, unit] = bytes < 1000 * 1024 ? [bytes / 1024, "KB"] : bytes < 1000 * 1024 ** 2 ? [bytes / 1024 ** 2, "MB"] : [bytes / 1024 ** 3, "GB"];
  const digits = unit === "KB" || size >= 100 ? 0 : 1;
  // A file with something in it is never "0 KB", as in Explorer.
  const shown = unit === "KB" && bytes > 0 ? Math.max(1, size) : size;
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(shown)} ${unit}`;
}

/** "21:24", "Yesterday", "Wed", "14 Sept". */
export function dayOrTime(clock: Clock, at: number, now: number): string {
  const days = daysBetween(at, now);
  if (days <= 0) return timeText(clock, at);
  if (days === 1) return "Yesterday";
  return days < 7 ? weekday(clock.locale, at, "short") : dayMonth(clock.locale, at, now);
}

/** "2.4 MB, 21:24"; a folder has no size of its own. */
export const fileWords = (clock: Clock, file: FileEntry, now: number): string => (file.folder ? "" : `${sizeText(clock.locale, file.bytes)}, `) + dayOrTime(clock, file.at, now);

/** "Just now", "5 min ago", then the time or the day. */
export function agoText(clock: Clock, at: number, now: number): string {
  const minutes = Math.floor((now - at) / MINUTE);
  if (minutes < 1) return "Just now";
  return minutes < 60 ? `${String(minutes)} min ago` : dayOrTime(clock, at, now);
}

/** What a download on its way is called. */
export const partName = ({ name }: FilePart): string => name ?? "New download";

/** "119 MB so far, 4.2 MB/s". No browser writes down how much there will be. */
export function partWords(locale: string, { bytes, speed }: FilePart): string {
  const had = `${sizeText(locale, bytes)} so far`;
  return speed === null ? had : `${had}, ${sizeText(locale, speed)}/s`;
}

/**
 * "Screenshot 21:14", "Northbound, 21:14" for a game: Windows names a
 * picture after the app and the moment, which is long and hard to read.
 */
export function shotName(clock: Clock, file: FileEntry, now: number): string {
  const name = bareName(file);
  const dated = /^(.+?),?[\s_-]+\(?(?:\d{4}[-_.]\d{1,2}[-_.]\d{1,2}|\d{1,2}[-_.]\d{1,2}[-_.]\d{4})\b/.exec(name)?.[1];
  const counted = /^(.+?) \(\d+\)$/.exec(name)?.[1];
  const said = dated ?? counted;
  return said === undefined ? name : `${said} ${dayOrTime(clock, file.at, now)}`;
}

/** Whether all of them came today. */
export const allToday = (files: readonly FileEntry[], now: number): boolean => files.length > 0 && files.every((file) => daysBetween(file.at, now) <= 0);

export const countToday = (files: Files): string => `${String(files.today)} today`;

/** Smaller copies already made. */
const shots = new Map<string, Shot>();
const MOST = 24;

/** The picture in a file. A file still being written is read again when it grew. */
export function useShot(core: Core, file: FileEntry | undefined, side: number): Shot | null {
  const key = file ? `${String(side)}|${String(file.bytes)}|${file.id}` : undefined;
  const id = file?.id;
  const [read, setRead] = useState<{ key: string; shot: Shot | null } | null>(null);
  const from = core.files;
  useEffect(() => {
    if (key === undefined || id === undefined || !from || shots.has(key)) return undefined;
    let gone = false;
    void from.picture(id, side).then((shot) => {
      if (shot) {
        const [oldest] = shots.keys();
        if (shots.size >= MOST && oldest !== undefined) shots.delete(oldest);
        shots.set(key, shot);
      }
      if (!gone) setRead({ key, shot });
    });
    return () => {
      gone = true;
    };
  }, [from, id, key, side]);
  if (key === undefined) return null;
  return shots.get(key) ?? (read?.key === key ? read.shot : null);
}

/** For tests. */
export function forgetShots(): void {
  shots.clear();
}

const SHOWN = 2000;

/** Copies a file, and says so for two seconds. */
export function useFileCopied(core: Core): [copied: string | null, copy: (id: string) => void] {
  const [last, setLast] = useState<{ id: string } | null>(null);
  useEffect(() => {
    if (last === null) return undefined;
    const timer = window.setTimeout(() => {
      setLast(null);
    }, SHOWN);
    return () => {
      window.clearTimeout(timer);
    };
  }, [last]);
  return [
    last?.id ?? null,
    (id) => {
      void core.files?.copy(id).then((copied) => {
        setLast(copied ? { id } : null);
      });
    },
  ];
}
