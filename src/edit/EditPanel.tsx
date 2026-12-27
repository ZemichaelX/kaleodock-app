import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, Ref } from "react";
import { Icon } from "../design/Icon";
import { lookAttributes } from "../design/look";
import type { DockEdge, GlassLook, PanelStage, WidgetKind } from "../ipc/bindings";
import { underHeadings } from "../library/catalogue";
import { firstOf, matching } from "./list";
import type { EditTile } from "./list";
import { useTileOut } from "./useTileOut";
import type { TileOut } from "./useTileOut";
import { WidgetGlyph } from "./WidgetGlyph";
import "./EditPanel.css";

export type Shelf = "apps" | "widgets";

/** A tile and the list it is in. */
export interface Picked {
  shelf: Shelf;
  tile: EditTile;
}

const SHELVES: readonly { value: Shelf; label: string }[] = [
  { value: "apps", label: "Apps" },
  { value: "widgets", label: "Widgets" },
];

/** Tiles under a heading, or without one. */
interface Group {
  key: string;
  heading?: string;
  label: string;
  shelf: Shelf;
  tiles: readonly EditTile[];
}

function Art({ shelf, tile, icons }: { shelf: Shelf; tile: EditTile; icons: ReadonlyMap<string, string> }) {
  if (shelf === "widgets") {
    return (
      <span className="edit-well">
        <WidgetGlyph kind={tile.id as WidgetKind} />
      </span>
    );
  }
  const icon = icons.get(tile.id);
  return icon ? (
    <img className="edit-icon" src={icon} alt="" draggable={false} />
  ) : (
    <span className="edit-icon edit-icon-blank">{tile.name.slice(0, 1)}</span>
  );
}

/** What a screen reader says for a tile. */
export function tileLabel({ name, inDock }: EditTile): string {
  return `${name}, ${inDock ? "in the dock" : "not in the dock"}`;
}

/** The tile an arrow key goes to: beside it in the list, or the nearest in the row above or below. */
function neighbour(all: readonly HTMLElement[], at: number, key: string): number {
  if (key === "Home") return 0;
  if (key === "End") return all.length - 1;
  if (key === "ArrowRight") return at + 1;
  if (key === "ArrowLeft") return at - 1;
  const box = all.map((tile) => tile.getBoundingClientRect());
  const from = box[at];
  if (!from) return -1;
  const down = key === "ArrowDown";
  const past = box.filter(({ top }) => (down ? top > from.top + 1 : top < from.top - 1)).map(({ top }) => top);
  const row = down ? Math.min(...past) : Math.max(...past);
  let best = -1;
  for (const [i, { top, left }] of box.entries()) {
    if (Math.abs(top - row) > 1) continue;
    if (best < 0 || Math.abs(left - from.left) < Math.abs((box[best]?.left ?? 0) - from.left)) best = i;
  }
  return best;
}

const ARROWS = new Set(["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp", "Home", "End"]);

export interface EditPanelProps {
  ref?: Ref<HTMLElement>;
  edge: DockEdge;
  stage: PanelStage;
  look: GlassLook;
  /** The room it has, in CSS px: no more than 60% of the work area. */
  width: number;
  height: number;
  /** The Scene whose dock it is, or "Desktop". */
  place: string;
  /** In the order they stand in for as long as the panel is open. */
  apps: readonly EditTile[];
  /** The Start menu's list is still being read, so there may be more. */
  reading?: boolean;
  widgets: readonly EditTile[];
  /** The widgets that were in the dock when it opened: they stand first. */
  first: readonly string[];
  icons: ReadonlyMap<string, string>;
  /** Something has been changed since it opened. */
  canUndo: boolean;
  /** What the last change did, for a screen reader. */
  said?: string;
  /** Apps came near what is seen: their icons are wanted. */
  onSeen?: (ids: readonly string[]) => void;
  onPress: (picked: Picked) => void;
  onUndo: () => void;
  onDone: () => void;
  /** A tile is dragged out of the panel. */
  out?: TileOut<Picked>;
  /** Tab past either end, or F6: the keyboard goes to the dock. */
  onLeave?: () => void;
  /** For the pictures: what it opens on. */
  opens?: { shelf?: Shelf; query?: string };
}

/**
 * Edit dock (KD-417): what is in the dock and what can be, beside the dock
 * itself. A press puts a tile in or takes it out at once, a drag puts it
 * where it is let go; Undo takes the last change back; Done, Esc or a press
 * in another app closes it.
 */
export function EditPanel({
  ref,
  edge,
  stage,
  look,
  width,
  height,
  place,
  apps,
  reading = false,
  widgets,
  first,
  icons,
  canUndo,
  said = "",
  onSeen,
  onPress,
  onUndo,
  onDone,
  out,
  onLeave,
  opens,
}: EditPanelProps) {
  const [shelf, setShelf] = useState<Shelf>(opens?.shelf ?? "apps");
  const [query, setQuery] = useState(opens?.query ?? "");
  /** The tile Tab stops at. */
  const [current, setCurrent] = useState<string | null>(null);
  const name = useId();
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState(false);
  const { of: draggable, ghost, cancel } = useTileOut(out);
  const typed = query.trim() !== "";

  const groups = useMemo((): Group[] => {
    if (typed) {
      const lists = { apps, widgets };
      return SHELVES.map(({ value, label }) => ({
        key: value,
        heading: label,
        label,
        shelf: value,
        tiles: matching(lists[value], query),
      }));
    }
    if (shelf === "apps") return [{ key: "apps", label: "Apps", shelf, tiles: apps }];
    const [front, rest] = firstOf(widgets, first);
    return [
      { key: "first", label: "Widgets", shelf, tiles: front },
      ...underHeadings(rest.map((tile) => ({ kind: tile.id, tile }))).map(({ category, widgets: under }) => ({
        key: category,
        heading: category,
        label: category,
        shelf,
        tiles: under.map(({ tile }) => tile),
      })),
    ];
  }, [apps, widgets, first, shelf, typed, query]);
  const shown = groups.filter(({ tiles }) => tiles.length > 0);
  const keys = shown.flatMap((group) => group.tiles.map((tile) => `${group.shelf}:${tile.id}`));
  const stop = current !== null && keys.includes(current) ? current : keys[0];

  /** Whether the tiles go on below what is seen, off a whole row. */
  const lookBelow = () => {
    const box = list.current;
    setMore((typed || shelf === "widgets") && box !== null && box.scrollTop + box.clientHeight < box.scrollHeight - 1);
  };
  useLayoutEffect(lookBelow, [typed, query, shelf, height]);

  const seen = keys.join("\n");
  useEffect(() => {
    if (!onSeen || !list.current) return undefined;
    const tiles = [...list.current.querySelectorAll<HTMLElement>("[data-app]")];
    const idOf = (tile: Element) => (tile instanceof HTMLElement ? (tile.dataset.app ?? "") : "");
    if (typeof IntersectionObserver !== "function") {
      onSeen(tiles.map(idOf));
      return undefined;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        onSeen(entries.filter(({ isIntersecting }) => isIntersecting).map(({ target }) => idOf(target)));
      },
      { root: list.current, rootMargin: "200px 0px" },
    );
    for (const tile of tiles) observer.observe(tile);
    return () => {
      observer.disconnect();
    };
  }, [onSeen, seen]);

  const onArrows = (event: KeyboardEvent) => {
    if (!ARROWS.has(event.key) || event.altKey || event.ctrlKey || event.shiftKey) return;
    const all = [...(list.current?.querySelectorAll<HTMLElement>(".edit-tile") ?? [])];
    const at = all.findIndex((tile) => tile === document.activeElement);
    if (at < 0) return;
    event.preventDefault();
    all[neighbour(all, at, event.key)]?.focus();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      if (cancel()) return;
      if (query === "") onDone();
      else {
        setQuery("");
        search.current?.focus();
      }
    } else if (event.ctrlKey && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "z") {
      // Of the dock, never of the search field.
      event.preventDefault();
      if (canUndo) onUndo();
    } else if (event.key === "F6") {
      event.preventDefault();
      onLeave?.();
    } else if (event.key === "Tab" && onLeave) {
      const last = event.shiftKey ? ".edit-undo" : `.edit-tile[tabindex="0"]`;
      const target = event.target;
      if (target instanceof Element && target.matches(last)) {
        event.preventDefault();
        onLeave();
      }
    }
  };

  return (
    <section
      ref={ref}
      className="cc cc-edit kd-glass"
      role="dialog"
      aria-label={`Edit dock, ${place}`}
      data-edge={edge}
      data-stage={stage}
      onKeyDown={onKeyDown}
      {...lookAttributes(look, {
        width: `${String(width)}px`,
        height: `${String(height)}px`,
      })}
    >
      <header className="edit-head">
        <h1>Edit dock</h1>
        <span className="edit-place">{place}</span>
        <button
          type="button"
          className="edit-button edit-undo"
          aria-label="Undo"
          title="Undo (Ctrl+Z)"
          aria-disabled={!canUndo || undefined}
          onClick={() => {
            if (canUndo) onUndo();
          }}
        >
          <Icon name="rotate-left" size={16} />
        </button>
        <button type="button" className="edit-button edit-done" onClick={onDone}>
          Done
        </button>
      </header>
      <div className="edit-find">
        <label className="edit-search">
          <Icon name="search" size={16} />
          <input
            ref={search}
            type="text"
            aria-label="Search apps and widgets"
            placeholder="Search apps and widgets"
            spellCheck={false}
            autoComplete="off"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
            }}
          />
        </label>
        <div className="edit-segments" role="radiogroup" aria-label="Show">
          {SHELVES.map(({ value, label }) => (
            <label key={value} className="edit-segment">
              <input
                type="radio"
                name={name}
                checked={!typed && value === shelf}
                onChange={() => {
                  setShelf(value);
                  setQuery("");
                }}
              />
              <span>{label}</span>
            </label>
          ))}
        </div>
      </div>
      <div
        ref={list}
        className="edit-list"
        key={typed ? "hits" : shelf}
        data-more={more || undefined}
        onScroll={lookBelow}
        onKeyDown={onArrows}
      >
        {shown.map((group) => (
          <div key={group.key} className="edit-group">
            {group.heading !== undefined && <h2>{group.heading}</h2>}
            <div className="edit-grid" role="group" aria-label={group.label}>
              {group.tiles.map((tile) => {
                const id = `${group.shelf}:${tile.id}`;
                return (
                  <button
                    key={id}
                    type="button"
                    className="edit-tile"
                    data-app={group.shelf === "apps" ? tile.id : undefined}
                    tabIndex={id === stop ? 0 : -1}
                    aria-label={tileLabel(tile)}
                    data-in={tile.inDock ? "" : undefined}
                    onFocus={() => {
                      setCurrent(id);
                    }}
                    onClick={() => {
                      onPress({ shelf: group.shelf, tile });
                    }}
                    {...draggable({ shelf: group.shelf, tile })}
                  >
                    <span className="edit-art" aria-hidden="true">
                      <Art shelf={group.shelf} tile={tile} icons={icons} />
                      {tile.inDock ? (
                        <span className="edit-dot" />
                      ) : (
                        <span className="edit-plus">
                          <Icon name="add" size={12} />
                        </span>
                      )}
                    </span>
                    <span className="edit-name">{tile.name}</span>
                  </button>
                );
              })}
            </div>
          </div>
        ))}
        {shown.length === 0 && (
          <p className="edit-none">{typed ? `Nothing called “${query.trim()}”.` : reading ? "Looking for your apps." : "No apps found."}</p>
        )}
      </div>
      {ghost && (
        <span className="edit-ghost" aria-hidden="true" style={{ left: ghost.x, top: ghost.y }}>
          <Art shelf={ghost.tile.shelf} tile={ghost.tile.tile} icons={icons} />
        </span>
      )}
      <span className="edit-status" role="status" aria-live="polite">
        {said}
      </span>
    </section>
  );
}
