import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { Icon } from "../design/Icon";
import { findCommands, useCommands } from "../widgets/local/commands";
import { lookAttributes } from "../design/look";
import { useLeave } from "../control/ControlCenter";
import { PanelFrame } from "../control/PanelFrame";
import { useReportSize } from "../control/panelSize";
import type {
  AppIcon,
  PanelView,
  SearchApp,
  SearchCore,
  SearchResults,
} from "../ipc/core";
import { useCoreValue } from "../ipc/useCoreValue";
import { useIcons } from "../dock/useApps";
import {
  MAX_COMMANDS,
  actionsOf,
  hintOf,
  itemsOf,
  labelOf,
  linesOf,
  menuOf,
  moved,
  primaryOf,
  viewOf,
  windowCount,
} from "./results";
import type { Action, Choice, Found, Item, View } from "./results";
import "./Search.css";

/** The card's height in Figma (689:64611), less where the screen has no room. */
export const SEARCH_HEIGHT = 560;
/** Pinned apps sit in rows of six (Figma 689:64972): Up and Down move a row. */
const PINNED_PER_ROW = 6;
/** The card's width in Figma, less where the screen is narrower (KD-116). */
const SEARCH_WIDTH = 680;

/** How many pinned tiles, 106 px and 2 between, a row of a card `wide` px wide has. */
export function pinnedPerRow(wide: number): number {
  return Math.min(PINNED_PER_ROW, Math.max(1, Math.floor((wide - 32 + 2) / 108)));
}

interface SearchProps {
  core: SearchCore;
}

/**
 * Start search (Figma 689:64611; docs/dock-behaviour.md, "Start search"):
 * the panel the dock's Search button opens. It finds apps, open windows,
 * Kaleo's own commands and calculations as you type, and lists the dock's pinned apps before
 * you do. Esc, a click elsewhere or a choice closes it.
 */
export function Search({ core }: SearchProps) {
  const panel = useCoreValue(core.getPanel, core.onPanel);
  if (panel?.kind !== "search") return null;
  // A new search starts empty: nothing of the last one carries over.
  return <SearchCard key={panel.seq} core={core} panel={panel} />;
}

/** Icons for result rows: the dock's, and those search loads for the rows on screen. */
function useSearchIcons(core: SearchCore, results: SearchResults | null) {
  const dock = useIcons(core);
  const [loaded, setLoaded] = useState<ReadonlyMap<string, string>>(new Map());
  const asked = useRef(new Set<string>());
  useEffect(() => {
    let active = true;
    let stop: (() => void) | undefined;
    void core
      .onSearchIcons((icons: AppIcon[]) => {
        if (!active) return;
        setLoaded((current) => {
          const next = new Map(current);
          for (const icon of icons) next.set(icon.key, icon.url);
          return next;
        });
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    return () => {
      active = false;
      stop?.();
    };
  }, [core]);
  useEffect(() => {
    if (!results) return;
    const keys = [
      ...results.apps.map((app) => app.icon),
      ...results.windows.map((hit) => hit.icon),
    ].filter(
      // The dock's apps have theirs from the dock.
      (key) =>
        key.startsWith("start:") && !dock.has(key) && !asked.current.has(key),
    );
    if (keys.length === 0) return;
    for (const key of keys) asked.current.add(key);
    void core.loadIcons(keys);
  }, [core, results, dock]);
  return useCallback(
    (key: string) => dock.get(key) ?? loaded.get(key),
    [dock, loaded],
  );
}

/** What the query finds, asked again as it changes and when the Start menu's list is read. */
function useResults(core: SearchCore, query: string, all: boolean) {
  const [results, setResults] = useState<SearchResults | null>(null);
  const [index, setIndex] = useState(0);
  useEffect(() => {
    let active = true;
    let stop: (() => void) | undefined;
    void core
      .onIndex(() => {
        if (active) setIndex((count) => count + 1);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    return () => {
      active = false;
      stop?.();
    };
  }, [core]);
  useEffect(() => {
    let active = true;
    void core.search(query, all).then((found) => {
      if (active) setResults(found);
    });
    return () => {
      active = false;
    };
  }, [core, query, all, index]);
  return results;
}

const NO_COMMANDS = {};

/** The Commands widget's commands `query` finds, how they stand, and a press on one. */
function useFound(core: SearchCore, query: string) {
  const found = useMemo(
    () => (core.commands ? findCommands(query).slice(0, MAX_COMMANDS) : []),
    [core.commands, query],
  );
  const { state, press } = useCommands(
    core.commands ?? NO_COMMANDS,
    found.map(({ key }) => key),
    undefined,
  );
  const commands: Found[] = found.map((command) => ({
    command,
    state: state(command.key),
  }));
  return { commands, press };
}

interface CardProps {
  core: SearchCore;
  panel: PanelView;
}

function SearchCard({ core, panel }: CardProps) {
  const wide = Math.min(SEARCH_WIDTH, panel.across ?? SEARCH_WIDTH);
  const [query, setQuery] = useState("");
  const [all, setAll] = useState(false);
  const [selected, setSelected] = useState(0);
  // The arrow keys moved last: the row shows the keyboard's ring and the
  // field gives up its own (Figma 689:65455).
  const [keyed, setKeyed] = useState(false);
  const results = useResults(core, query, all);
  const iconOf = useSearchIcons(core, results);
  const { commands, press } = useFound(core, results?.query ?? "");
  const ready = results !== null;
  const root = useReportSize(core, panel, ready);
  useLeave(core, panel, root);
  const input = useRef<HTMLInputElement>(null);
  const ids = useId();
  const listId = `${ids}-list`;
  const view: View | null = results ? viewOf(results, all, commands) : null;
  const items = view ? itemsOf(view) : [];
  const at = items.length === 0 ? -1 : Math.min(selected, items.length - 1);
  const current = at >= 0 ? items[at] : undefined;
  const optionId = (item: Item) => `${ids}-${item.id}`;
  const shown = panel.stage === "show";
  // An app's menu ("Pin to dock"), where it opens in the card.
  const [menu, setMenu] = useState<{
    id: string;
    x: number;
    y: number;
    /** Opened by the menu key: its row shows the keyboard's ring. */
    keyed: boolean;
  } | null>(null);
  const menuItem = menu
    ? items.find((item) => item.id === menu.id)
    : undefined;
  const offered = menuOf(menuItem);
  const menuOpen = offered !== null;
  const closeMenu = useCallback(() => {
    setMenu(null);
    // Typing goes to the field again.
    input.current?.focus();
  }, []);
  /** Opens `item`'s menu at a point of the window, kept inside the card. */
  const openMenu = (item: Item, x: number, y: number, keyed: boolean) => {
    const card = root.current?.getBoundingClientRect();
    if (!card || !menuOf(item)) return;
    setMenu({
      id: item.id,
      keyed,
      x: Math.max(8, Math.min(x - card.left, card.width - MENU_WIDTH - 8)),
      y: Math.max(8, Math.min(y - card.top, card.height - MENU_HEIGHT - 8)),
    });
  };

  useEffect(() => {
    // It took the keyboard: typing goes to the field.
    if (shown && ready) input.current?.focus();
  }, [shown, ready]);

  const close = useCallback(() => {
    void core.closePanel(panel.seq);
  }, [core, panel.seq]);

  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        // Esc closes the menu first, then search.
        if (menuOpen) closeMenu();
        else close();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [close, closeMenu, menuOpen]);

  const choose = useCallback(
    (choice: Choice) => {
      if (choice.kind !== "command") {
        void core.choose(choice);
        return;
      }
      // Search closes once it is done, and stays for a question or a
      // command Windows refused.
      void press(choice.key).then((came) => {
        if (came === "done") close();
      });
    },
    [core, press, close],
  );

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    const row = view?.kind === "pinned" ? pinnedPerRow(wide) : 1;
    const step =
      event.key === "ArrowDown"
        ? row
        : event.key === "ArrowUp"
          ? -row
          : view?.kind === "pinned" &&
              event.key === "ArrowRight" &&
              query === ""
            ? 1
            : view?.kind === "pinned" &&
                event.key === "ArrowLeft" &&
                query === ""
              ? -1
              : 0;
    if (step !== 0) {
      event.preventDefault();
      setKeyed(true);
      setSelected(moved(at, step, items.length));
    } else if (
      event.key === "ContextMenu" ||
      (event.key === "F10" && event.shiftKey)
    ) {
      // The menu key: the chosen row's menu, under the row.
      event.preventDefault();
      const row = current
        ? document.getElementById(optionId(current))?.getBoundingClientRect()
        : undefined;
      if (current && row) {
        setKeyed(true);
        openMenu(current, row.left + 24, row.bottom - 4, true);
      }
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (current) choose(primaryOf(current));
    }
  };

  const onType = (text: string) => {
    setQuery(text);
    setSelected(0);
    setKeyed(false);
    if (text !== "") setAll(false);
  };

  const showAll = (on: boolean) => {
    setAll(on);
    setSelected(0);
    setKeyed(false);
    input.current?.focus();
  };

  // Nothing is drawn before the first results: the core keeps the window
  // clipped away meanwhile.
  if (!view || !results) return null;
  const room = results.room ?? 0;
  const height =
    room > 0 ? Math.min(SEARCH_HEIGHT, Math.floor(room)) : SEARCH_HEIGHT;
  const row = (item: Item, at: number, tile: boolean) => (
    <ResultRow
      key={item.id}
      id={optionId(item)}
      item={item}
      tile={tile}
      selected={item === current}
      keyed={keyed}
      icon={iconOf(
        item.kind === "app"
          ? item.app.icon
          : item.kind === "window"
            ? item.hit.icon
            : "",
      )}
      onChoose={() => {
        setSelected(at);
        choose(primaryOf(item));
      }}
      onMenu={(x, y) => {
        setSelected(at);
        openMenu(item, x, y, false);
      }}
    />
  );
  let body: ReactNode;
  if (view.kind === "none") {
    body = <NoResults query={view.query} />;
  } else if (view.kind === "pinned") {
    body = (
      <div className="search-pinned">
        <div className="search-heading">
          <span id={`${ids}-pinned`}>Pinned</span>
          <button
            type="button"
            className="search-link"
            onClick={() => {
              showAll(true);
            }}
          >
            All apps
            <Icon name="chevron-right" size={16} />
          </button>
        </div>
        {view.items.length === 0 ? (
          <p
            className="search-empty"
            id={listId}
            role="listbox"
            aria-labelledby={`${ids}-pinned`}
          >
            Apps you pin to the dock show here.
          </p>
        ) : (
          <div
            className="search-grid"
            id={listId}
            role="listbox"
            aria-labelledby={`${ids}-pinned`}
          >
            {view.items.map((item, at) => row(item, at, true))}
          </div>
        )}
      </div>
    );
  } else {
    body = (
      <div className="search-body">
        <div
          className="search-list"
          id={listId}
          role="listbox"
          aria-label="Results"
        >
          {view.all && (
            <div className="search-heading">
              <button
                type="button"
                className="search-link"
                onClick={() => {
                  showAll(false);
                }}
              >
                <Icon name="chevron-left" size={16} />
                Pinned
              </button>
            </div>
          )}
          {view.groups.map((group, at) => {
            const heading = `${ids}-group-${String(at)}`;
            return (
              <div
                key={group.label}
                className="search-group"
                role="group"
                aria-labelledby={heading}
              >
                <span className="search-group-label" id={heading}>
                  {group.label}
                </span>
                {group.items.map((item) =>
                  row(item, items.indexOf(item), false),
                )}
              </div>
            );
          })}
        </div>
        {current && (
          <Details item={current} iconOf={iconOf} onChoose={choose} />
        )}
      </div>
    );
  }
  return (
    <PanelFrame frame={panel.frame}>
      <section
        ref={root}
        className="cc cc-search kd-glass"
        role="dialog"
        aria-label="Search"
        data-edge={panel.edge}
        data-stage={panel.stage}
        data-keyed={keyed ? "" : undefined}
        {...lookAttributes(panel.look, {
          width: `${String(wide)}px`,
          height: `${String(height)}px`,
        })}
      >
        <div className="search-field">
          <Icon name="search" size={16} />
          <input
            ref={input}
            className="search-input"
            type="text"
            role="combobox"
            aria-label="Search"
            aria-autocomplete="list"
            aria-expanded={items.length > 0}
            aria-controls={listId}
            aria-activedescendant={current ? optionId(current) : undefined}
            placeholder="Search apps, windows and commands"
            spellCheck={false}
            autoComplete="off"
            value={query}
            onChange={(event) => {
              onType(event.target.value);
            }}
            onKeyDown={onKeyDown}
          />
          <kbd className="search-esc">Esc</kbd>
        </div>
        {body}
        {view.kind !== "none" && <p className="search-hint">{hintOf(current)}</p>}
        {menu && menuItem && offered && (
          <RowMenu
            label={linesOf(menuItem).title}
            action={offered}
            x={menu.x}
            y={menu.y}
            keyed={menu.keyed}
            onChoose={() => {
              choose(offered.choice);
              closeMenu();
            }}
            onClose={closeMenu}
          />
        )}
      </section>
    </PanelFrame>
  );
}

/**
 * The click a press is about to become is taken away, once. A press that
 * closes a menu does nothing else, as in Windows' own menus: without this
 * the menu closed on the press and the click still reached the row under
 * it, which opened that app (KD-287). A press that never becomes a click
 * (the pointer let go elsewhere) leaves nothing behind: the next press
 * starts afresh.
 */
function swallowItsClick() {
  const eat = (event: MouseEvent) => {
    event.stopPropagation();
    event.preventDefault();
  };
  window.addEventListener("click", eat, { capture: true, once: true });
  // Not heard for the press that is under way: only for the next one.
  window.addEventListener(
    "pointerdown",
    () => {
      window.removeEventListener("click", eat, true);
    },
    { capture: true, once: true },
  );
}

/** The row's menu is one row of the app's menu in the dock (src/menu/Menu.css). */
const MENU_WIDTH = 184;
const MENU_HEIGHT = 40;

interface RowMenuProps {
  /** The app it is for: what Narrator reads for the menu. */
  label: string;
  action: Action;
  x: number;
  y: number;
  keyed: boolean;
  onChoose: () => void;
  onClose: () => void;
}

/**
 * An app's menu in Start search: "Pin to dock" or "Unpin from dock". It is
 * drawn in the card, not as a window of its own, so search keeps the
 * keyboard and stays open. It takes the keyboard while it is open; Esc,
 * Tab, a press elsewhere and losing the keyboard close it.
 */
function RowMenu({
  label,
  action,
  x,
  y,
  keyed,
  onChoose,
  onClose,
}: RowMenuProps) {
  const row = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    row.current?.focus();
  }, []);
  useEffect(() => {
    const onPress = (event: PointerEvent) => {
      if (event.target instanceof Node && box.current?.contains(event.target))
        return;
      // The press only closes the menu: the click it becomes goes with
      // it, and never opens the app it landed on (KD-287).
      if (event.button === 0) swallowItsClick();
      onClose();
    };
    window.addEventListener("pointerdown", onPress, true);
    return () => {
      window.removeEventListener("pointerdown", onPress, true);
    };
  }, [onClose]);
  return (
    <div
      ref={box}
      className="search-menu"
      role="menu"
      aria-label={label}
      data-keyed={keyed ? "" : undefined}
      style={{ left: `${String(x)}px`, top: `${String(y)}px` }}
      onKeyDown={(event) => {
        if (event.key === "Tab") {
          event.preventDefault();
          onClose();
        }
      }}
      onContextMenu={(event) => {
        event.preventDefault();
      }}
    >
      <button
        ref={row}
        type="button"
        role="menuitem"
        className="menu-row search-menu-row"
        onClick={onChoose}
        onBlur={onClose}
      >
        <Icon name={action.icon} size={16} />
        <span className="search-menu-label">{action.label}</span>
      </button>
    </div>
  );
}

interface RowProps {
  id: string;
  item: Item;
  /** A pinned app's tile in the grid, not a row of the list. */
  tile: boolean;
  selected: boolean;
  keyed: boolean;
  icon: string | undefined;
  onChoose: () => void;
  /** A right-click on it, at this point of the window. */
  onMenu: (x: number, y: number) => void;
}

function ResultRow({
  id,
  item,
  tile,
  selected,
  keyed,
  icon,
  onChoose,
  onMenu,
}: RowProps) {
  const { title, detail } = linesOf(item);
  return (
    <div
      id={id}
      role="option"
      aria-selected={selected}
      aria-label={labelOf(item)}
      className={tile ? "search-tile" : "search-row"}
      data-selected={selected ? "" : undefined}
      data-keyed={selected && keyed ? "" : undefined}
      onMouseDown={(event) => {
        // The field keeps the keyboard.
        event.preventDefault();
      }}
      onClick={onChoose}
      onContextMenu={(event) => {
        // Never the browser's own menu; an app's row has ours.
        event.preventDefault();
        onMenu(event.clientX, event.clientY);
      }}
    >
      <Picture item={item} icon={icon} size={tile ? 32 : 28} />
      {tile ? (
        <span className="search-tile-name">{title}</span>
      ) : (
        <span className="search-row-text">
          <span className="search-row-title">{title}</span>
          <span className="search-row-detail">{detail}</span>
        </span>
      )}
      {!tile && item.kind === "app" && item.app.windows.length > 1 && (
        <span className="search-pill">
          {windowCount(item.app.windows.length)}
        </span>
      )}
    </div>
  );
}

/** The app's icon, or a tile for what has none (a calculation, an icon not loaded yet). */
function Picture({
  item,
  icon,
  size,
}: {
  item: Item;
  icon: string | undefined;
  size: 28 | 32 | 48;
}) {
  if (item.kind === "calc") {
    return (
      <span className="search-kind" data-size={size}>
        <Icon name="calculator" size={size === 48 ? 24 : 16} />
      </span>
    );
  }
  if (item.kind === "command") {
    return (
      <span className="search-kind" data-size={size}>
        <Icon name={item.found.command.icon} size={size === 48 ? 24 : 16} />
      </span>
    );
  }
  if (icon)
    return (
      <img
        className="search-app"
        src={icon}
        alt=""
        width={size}
        height={size}
        draggable={false}
      />
    );
  return <span className="search-well" data-size={size} />;
}

interface DetailsProps {
  item: Item;
  iconOf: (key: string) => string | undefined;
  onChoose: (choice: Choice) => void;
}

/** The pane beside the results (Figma 689:65104): what the row is and what can be done with it. */
function Details({ item, iconOf, onChoose }: DetailsProps) {
  const actions = actionsOf(item);
  const buttons = actions.map((action) => (
    <button
      key={action.id}
      type="button"
      className="search-action"
      data-primary={action.primary ? "" : undefined}
      onClick={() => {
        onChoose(action.choice);
      }}
    >
      <Icon name={action.icon} size={16} />
      {action.label}
    </button>
  ));
  if (item.kind === "calc") {
    return (
      <div className="search-details">
        <div className="search-calc">
          <span className="search-calc-expression">{item.calc.expression}</span>
          <span className="search-calc-result">{item.calc.result}</span>
        </div>
        <div className="search-actions">{buttons}</div>
      </div>
    );
  }
  if (item.kind === "command") {
    const { command, state } = item.found;
    return (
      <div className="search-details">
        <div className="search-detail-head">
          <Picture item={item} icon={undefined} size={48} />
          <span className="search-detail-name">{command.name}</span>
          <span className="search-detail-sub">
            {state.said ?? (state.on ? "On" : command.words)}
          </span>
        </div>
        <div className="search-divider" />
        <div className="search-actions">{buttons}</div>
      </div>
    );
  }
  const app: SearchApp | undefined = item.kind === "app" ? item.app : undefined;
  const iconKey = item.kind === "app" ? item.app.icon : item.hit.icon;
  const name =
    item.kind === "app" ? item.app.name : item.hit.window.title || item.hit.app;
  const running = app ? app.windows.length : 0;
  const subtitle =
    item.kind === "window"
      ? `${item.hit.app} window`
      : running > 0
        ? `${windowCount(running)} open`
        : "App, not running";
  return (
    <div className="search-details">
      <div className="search-detail-head">
        <Picture item={item} icon={iconOf(iconKey)} size={48} />
        <span className="search-detail-name">{name}</span>
        <span className="search-detail-sub">{subtitle}</span>
      </div>
      <div className="search-divider" />
      {app && running > 0 && (
        <div className="search-windows">
          {app.windows.map((window) => (
            <button
              key={window.id}
              type="button"
              className="search-window"
              aria-label={`${window.title || app.name}, switch to this window`}
              onClick={() => {
                onChoose({ kind: "window", id: window.id });
              }}
            >
              <Picture item={item} icon={iconOf(iconKey)} size={28} />
              <span className="search-row-text">
                <span className="search-row-title">
                  {window.title || app.name}
                </span>
                <span className="search-row-detail">Switch to this window</span>
              </span>
            </button>
          ))}
        </div>
      )}
      <div className="search-actions">{buttons}</div>
    </div>
  );
}

// The keyboard stays in the search box, so nothing here is ever focused:
// a status is what a screen reader reads out without it, as the window
// switcher's "No windows match" does (KD-297).
function NoResults({ query }: { query: string }) {
  return (
    <div className="search-none" role="status">
      <span className="search-kind search-none-well" data-size={48}>
        <Icon name="search" size={24} />
      </span>
      <span className="search-none-title">{`No results for “${query}”`}</span>
      <p className="search-none-text">
        Check the spelling, or try an app or window name. Search covers the apps
        in your Start menu, the windows you have open and Kaleo Dock’s commands.
      </p>
    </div>
  );
}
