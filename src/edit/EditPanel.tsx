import "../design/allIcons";
import "../widgets/online/icons";
import { useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode, Ref } from "react";
import { Icon } from "../design/Icon";
import { lookAttributes } from "../design/look";
import type { DockEdge, GlassLook, PanelStage, WidgetKind } from "../ipc/bindings";
import { Glyph } from "../widgets/local/Glyph";
import { GithubLogo, NetlifyLogo, VercelLogo } from "../widgets/online/logos";
import { GLYPHS } from "./glyphs";
import type { Mark } from "./glyphs";
import { inOrder, matching } from "./list";
import type { EditTile } from "./list";
import "./EditPanel.css";

export type Shelf = "apps" | "widgets";

const SHELVES: readonly { value: Shelf; label: string }[] = [
  { value: "apps", label: "Apps" },
  { value: "widgets", label: "Widgets" },
];

const LOGOS: Record<Mark, ReactNode> = {
  github: <GithubLogo size={20} />,
  vercel: <VercelLogo size={20} />,
  netlify: <NetlifyLogo size={20} />,
};

function WidgetGlyph({ kind }: { kind: WidgetKind }) {
  const glyph = GLYPHS[kind] ?? "more-horizontal";
  return (
    <span className="edit-well">
      {typeof glyph === "string" ? <Glyph name={glyph} size={20} /> : LOGOS[glyph.mark]}
    </span>
  );
}

function AppIcon({ name, icon }: { name: string; icon: string | undefined }) {
  return icon ? (
    <img className="edit-icon" src={icon} alt="" draggable={false} />
  ) : (
    <span className="edit-icon edit-icon-blank">
      {name.slice(0, 1)}
    </span>
  );
}

interface GridProps {
  label: string;
  tiles: readonly EditTile[];
  drawing: (tile: EditTile) => ReactNode;
  onPress: (tile: EditTile) => void;
}

/** Tiles in rows of seven: one stop for Tab, the arrow keys go through them. */
function Grid({ label, tiles, drawing, onPress }: GridProps) {
  const [current, setCurrent] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const stop = Math.min(current, tiles.length - 1);
  const onKeyDown = (event: KeyboardEvent) => {
    const all = [...(box.current?.querySelectorAll<HTMLElement>(".edit-tile") ?? [])];
    const first = all[0];
    if (!first) return;
    const across = Math.max(1, all.findIndex((tile) => tile.offsetTop !== first.offsetTop));
    const row = all.every((tile) => tile.offsetTop === first.offsetTop) ? all.length : across;
    const steps: Partial<Record<string, number>> = {
      ArrowRight: stop + 1,
      ArrowLeft: stop - 1,
      ArrowDown: stop + row,
      ArrowUp: stop - row,
      Home: 0,
      End: all.length - 1,
    };
    const to = steps[event.key];
    if (to === undefined || event.altKey || event.ctrlKey) return;
    event.preventDefault();
    const next = all[to];
    if (!next) return;
    setCurrent(to);
    next.focus();
  };
  return (
    <div ref={box} className="edit-grid" role="group" aria-label={label} onKeyDown={onKeyDown}>
      {tiles.map((tile, at) => (
        <button
          key={tile.id}
          type="button"
          className="edit-tile"
          tabIndex={at === stop ? 0 : -1}
          aria-label={`${tile.name}, ${tile.inDock ? "in the dock" : "not in the dock"}`}
          data-in={tile.inDock ? "" : undefined}
          onFocus={() => {
            setCurrent(at);
          }}
          onClick={() => {
            onPress(tile);
          }}
        >
          <span className="edit-art" aria-hidden="true">
            {drawing(tile)}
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
      ))}
    </div>
  );
}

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
  apps: readonly EditTile[];
  widgets: readonly EditTile[];
  /** The order each list opened with. */
  order: Readonly<Record<Shelf, readonly string[]>>;
  icons: ReadonlyMap<string, string>;
  /** Something has been changed since it opened. */
  canUndo: boolean;
  onPress: (shelf: Shelf, tile: EditTile) => void;
  onUndo: () => void;
  onDone: () => void;
  /** For the pictures: what it opens on. */
  opens?: { shelf?: Shelf; query?: string };
}

/**
 * Edit dock (KD-417): what is in the dock and what can be, beside the dock
 * itself. A press puts a tile in or takes it out at once; Undo takes the
 * last change back; Done, Esc or a press in another app closes it.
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
  widgets,
  order,
  icons,
  canUndo,
  onPress,
  onUndo,
  onDone,
  opens,
}: EditPanelProps) {
  const [shelf, setShelf] = useState<Shelf>(opens?.shelf ?? "apps");
  const [query, setQuery] = useState(opens?.query ?? "");
  const group = useId();
  const list = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState(false);
  const lists = useMemo(
    () => ({ apps: inOrder(apps, order.apps), widgets: inOrder(widgets, order.widgets) }),
    [apps, widgets, order],
  );
  const typed = query.trim() !== "";
  const shown = SHELVES.filter(({ value }) => typed || value === shelf)
    .map(({ value, label }) => ({ value, label, tiles: typed ? matching(lists[value], query) : lists[value] }))
    .filter(({ tiles }) => tiles.length > 0);
  /** Whether the hits go on below what is seen. */
  const lookBelow = () => {
    const box = list.current;
    setMore(typed && box !== null && box.scrollTop + box.clientHeight < box.scrollHeight - 1);
  };
  useLayoutEffect(lookBelow, [typed, query, height]);
  const drawing = (value: Shelf) => (tile: EditTile) =>
    value === "apps" ? <AppIcon name={tile.name} icon={icons.get(tile.id)} /> : <WidgetGlyph kind={tile.id as WidgetKind} />;
  return (
    <section
      ref={ref}
      className="cc cc-edit kd-glass"
      role="dialog"
      aria-label={`Edit dock, ${place}`}
      data-edge={edge}
      data-stage={stage}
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
                name={group}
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
      <div ref={list} className="edit-list" key={typed ? "hits" : shelf} data-more={more || undefined} onScroll={lookBelow}>
        {shown.map(({ value, label, tiles }) => (
          <div key={value} className="edit-group">
            {typed && <h2>{label}</h2>}
            <Grid
              label={label}
              tiles={tiles}
              drawing={drawing(value)}
              onPress={(tile) => {
                onPress(value, tile);
              }}
            />
          </div>
        ))}
        {shown.length === 0 && <p className="edit-none">{typed ? `Nothing called “${query.trim()}”.` : "No apps found yet."}</p>}
      </div>
    </section>
  );
}
