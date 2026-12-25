import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { Found, LocalCore, WebSearch } from "./core";
import { AppIcon } from "./AppIcon";
import { Glyph } from "./Glyph";
import type { Row } from "./search";
import { ENGINES, FILES, KINDS, fewOf, foundIcon, sections, useFound } from "./search";

type FindCore = Pick<LocalCore, "find" | "apps" | "takeKeyboard">;

interface FinderProps {
  core: FindCore;
  /** How many results the size has room for; L has them all, under heads. */
  room: number | "all";
  placeholder: string;
  engine: WebSearch;
  /** The keyboard goes to the field as it appears. */
  autoFocus?: boolean;
  /** What stands under the field until something is typed. */
  children?: ReactNode;
  onOpened: (found: Found) => void;
  /** Escape in an empty field, and after something was opened. */
  onLeave?: () => void;
  /** For tests and the design shots. */
  fixed?: { query: string; found: Found[] } | undefined;
}

/** A thing found: its icon, its name and where it is. At S and M on one line. */
export function FoundRow({ core, row, active, small, onPress }: { core: Pick<LocalCore, "apps">; row: Found; active: boolean; small: boolean; onPress: () => void }) {
  const words = row.place ?? KINDS[row.kind];
  const picture = row.kind === "app" ? <AppIcon core={core} app={row} px={16} /> : <Glyph name={foundIcon(row)} />;
  return (
    <button type="button" className="kl-plain kl-found-row" data-active={active ? "" : undefined} data-small={small ? "" : undefined} aria-label={`Open ${row.name}. ${words}`} title={row.name} onClick={onPress}>
      {small ? picture : <span className="kl-found-tile">{picture}</span>}
      <span className="kl-found-words">
        <span className="kd-w-label kl-ink kl-cut">{row.name}</span>
        <span className="kd-w-caption kl-cut kl-found-place">{words}</span>
      </span>
    </button>
  );
}

/**
 * A field that finds apps, files and pages of Windows Settings, and opens
 * one with Enter or a press (Figma 213:2677). The last row looks the words
 * up on the web, in the browser.
 */
export function Finder({ core, room: most, placeholder, engine, autoFocus, children, onOpened, onLeave, fixed }: FinderProps) {
  const [query, setQuery] = useState(fixed?.query ?? "");
  const [at, setAt] = useState(0);
  const { found, busy, all } = useFound(core, query, fixed?.found);
  const asked = query.trim();
  // The line that some files are missing takes a row's place.
  const room = all || most === "all" ? most : most - 1;
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLSpanElement>(null);
  const { takeKeyboard } = core;
  useEffect(() => {
    if (!autoFocus) return;
    takeKeyboard();
    field.current?.focus();
  }, [autoFocus, takeKeyboard]);
  // The row picked with the arrow keys stays in sight.
  useEffect(() => {
    if (at > 0) list.current?.querySelector("[data-active]")?.scrollIntoView({ block: "nearest" });
  }, [at]);

  const heads = room === "all" ? sections(found) : [{ title: "", rows: fewOf(found, room) }];
  const rows: Row[] = heads.flatMap((head) => head.rows);
  // Until the files have answered, "nothing found" isn't known.
  if (asked !== "" && (room === "all" || rows.length < room) && !busy) rows.push({ kind: "web" });
  const active = Math.min(at, rows.length - 1);

  const open = (row: Row) => {
    if (row.kind === "web") core.find?.web(asked, engine);
    else {
      core.find?.open(row);
      onOpened(row);
    }
    setQuery("");
    setAt(0);
    onLeave?.();
  };
  const web = `Search ${ENGINES[engine]}`;

  return (
    <div
      className="kl-finder"
      data-all={room === "all" ? "" : undefined}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          if (query === "") onLeave?.();
          setQuery("");
          setAt(0);
        } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          setAt(Math.max(0, Math.min(rows.length - 1, active + (event.key === "ArrowDown" ? 1 : -1))));
        }
      }}
    >
      <label className="kl-search kl-find">
        <Glyph name="search" />
        <input
          ref={field}
          className="kd-w-label"
          type="text"
          value={query}
          placeholder={placeholder}
          aria-label={placeholder}
          maxLength={100}
          spellCheck={false}
          onFocus={() => {
            takeKeyboard();
          }}
          onChange={(event) => {
            setQuery(event.target.value);
            setAt(0);
          }}
          onKeyDown={(event) => {
            const row = rows[active];
            if (event.key === "Enter" && !event.nativeEvent.isComposing && row) open(row);
          }}
        />
      </label>
      {asked === "" ? (
        children
      ) : (
        <span ref={list} className="kl-scroll kl-founds" aria-busy={busy}>
          {heads.filter((head) => head.rows.length > 0).map(({ title, rows: some }) => (
            <span key={title} className="kl-found-part">
              {title === "" ? null : <span className="kd-w-caption">{title === FILES && !all ? `${title}. Too many to search them all.` : title}</span>}
              {some.map((row) => (
                <FoundRow key={`${row.kind} ${row.id}`} core={core} row={row} active={rows[active] === row} small={room !== "all"} onPress={() => { open(row); }} />
              ))}
            </span>
          ))}
          {rows.at(-1)?.kind === "web" ? (
            <button type="button" className="kl-plain kl-found-row" data-small="" data-active={rows[active]?.kind === "web" ? "" : undefined} aria-label={`${web} for ${asked}`} onClick={() => { open({ kind: "web" }); }}>
              <Glyph name="globe" />
              <span className="kl-found-words">
                <span className="kd-w-label kl-ink kl-cut">{asked}</span>
                <span className="kd-w-caption kl-cut kl-found-place">{web}</span>
              </span>
            </button>
          ) : null}
          {all || heads.some(({ title }) => title === FILES) ? null : <span className="kd-w-caption">Too many files to search them all.</span>}
        </span>
      )}
    </div>
  );
}
