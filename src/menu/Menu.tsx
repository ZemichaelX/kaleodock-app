import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import { lookAttributes } from "../design/look";
import type { MenuApp, MenuCore, MenuIcon, MenuItem, MenuSection, MenuView, MenuWidget } from "../ipc/core";
import { followLatest } from "../ipc/latest";
import "./Menu.css";

/**
 * Each menu icon's Kitset drawing (mapping.json: Document, Desktop, Pin, Pin off, Dismiss, Checkmark;
 * the jump list's folder, web page, private window and End task from Figma 826:35045).
 */
const MENU_ICONS: Record<Exclude<MenuIcon, "none">, IconName> = {
  document: "file",
  folder: "folder-open",
  web: "globe",
  private: "eye-off",
  desktop: "monitor",
  pin: "pin",
  pinOff: "pin-off",
  dismiss: "close",
  endTask: "close-circle",
  check: "check",
};

/** Parts as drawn: scrolling parts that follow one another share one area. */
type Block = { scrolls: false; section: MenuSection } | { scrolls: true; sections: MenuSection[] };

function blocks(sections: MenuSection[]): Block[] {
  const out: Block[] = [];
  for (const section of sections) {
    const last = out.at(-1);
    if (section.scrolls && last?.scrolls) last.sections.push(section);
    else if (section.scrolls) out.push({ scrolls: true, sections: [section] });
    else out.push({ scrolls: false, section });
  }
  return out;
}

/** What the file groups keep in a menu that is too tall: two rows, or all of a shorter list. */
function leastHeight(sections: MenuSection[], divider: boolean): number {
  const all = sections.reduce((sum, { heading, items }) => sum + (heading ? 26 : 0) + 32 * items.length, 0);
  return Math.min(64, all) + (divider ? 9 : 0);
}

/** The menu from the core, and the latest one only. */
function useMenu(core: MenuCore): MenuView | null {
  const [menu, setMenu] = useState<MenuView | null>(null);
  useEffect(() => followLatest(core.onMenu, core.getMenu, setMenu), [core]);
  return menu;
}

/** Up, Down, Home and End move between rows, wrapping round. */
function moveFocus(event: KeyboardEvent<HTMLDivElement>) {
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>("[role=menuitem]")];
  if (rows.length === 0) return false;
  const at = rows.findIndex((row) => row === document.activeElement);
  const last = rows.length - 1;
  let next: number;
  if (event.key === "ArrowDown") next = at < 0 || at === last ? 0 : at + 1;
  else if (event.key === "ArrowUp") next = at <= 0 ? last : at - 1;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = last;
  else return false;
  rows[next]?.focus({ focusVisible: true });
  return true;
}

/** The page has the window this menu is drawn in, not the last popup's. */
function hasWindow({ width, height }: MenuView): boolean {
  const scale = window.devicePixelRatio || 1;
  return Math.abs(window.innerWidth - width / scale) <= 1 && Math.abs(window.innerHeight - height / scale) <= 1;
}

interface MenuProps {
  core: MenuCore;
}

/**
 * A menu of the dock (Figma "App menu" 464:27614): a Clear glass card of
 * rows in parts, a heading over the first part where it has one, dividers
 * between parts. The core sizes and places the window to the card
 * (crates/core/src/menu.rs) and reveals it once this has painted.
 */
export function Menu({ core }: MenuProps) {
  const menu = useMenu(core);
  const card = useRef<HTMLDivElement>(null);

  // Keyboard focus: the first row when opened from the keyboard, else the
  // card itself, so the arrow keys work from the first press. "More apps"
  // follows the dock while it is open: the keyboard stays on its row, or on
  // the card once that row is gone.
  const focused = useRef<number | null>(null);
  useLayoutEffect(() => {
    const element = card.current;
    if (!menu || !element) {
      focused.current = null;
      return;
    }
    if (focused.current === menu.seq) {
      if (!element.contains(document.activeElement)) element.focus({ preventScroll: true });
      return;
    }
    focused.current = menu.seq;
    const first = element.querySelector<HTMLElement>("[role=menuitem]");
    if (menu.keyboard && first) first.focus({ focusVisible: true });
    else element.focus({ preventScroll: true });
  }, [menu]);

  // Painted, and in its own window: in the shorter one of the menu before,
  // the files give way and the rows below them stand elsewhere (KD-438). If
  // the window's size never comes, the core reveals the menu as it is.
  useEffect(() => {
    if (!menu) return;
    let frame = 0;
    const report = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        frame = requestAnimationFrame(() => {
          // Else `resize` asks again.
          if (hasWindow(menu)) void core.menuDrawn(menu.seq);
        });
      });
    };
    report();
    window.addEventListener("resize", report);
    return () => {
      window.removeEventListener("resize", report);
      cancelAnimationFrame(frame);
    };
  }, [core, menu]);

  if (!menu) return null;
  const choose = (id: number | null) => {
    void core.choose(menu.seq, id);
  };
  const apps = new Map(menu.apps.map((app) => [app.id, app]));
  const widgets = new Map(menu.widgets.map((widget) => [widget.id, widget]));
  return (
    <div
      ref={card}
      className="menu kd-glass"
      role="menu"
      tabIndex={-1}
      {...lookAttributes(menu.look)}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          choose(null);
        } else if (moveFocus(event)) {
          event.preventDefault();
        }
      }}
    >
      <div className="menu-list">
        {blocks(menu.sections).map((block, index) => {
          const key = `${String(menu.seq)}-${String(index)}`;
          const divider = index > 0 && <div className="menu-divider" role="separator" />;
          if (!block.scrolls) {
            return (
              <div className="menu-part" key={key}>
                {divider}
                <Part section={block.section} apps={apps} widgets={widgets} choose={choose} />
              </div>
            );
          }
          return (
            <div className="menu-part menu-files" key={key} style={{ minHeight: leastHeight(block.sections, index > 0) }}>
              {divider}
              <div className="menu-scroll">
                {block.sections.map((section, at) => (
                  <Part key={String(at)} section={section} apps={apps} widgets={widgets} choose={choose} />
                ))}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}

interface PartProps {
  section: MenuSection;
  /** The app of each row that stands for one ("More apps"). */
  apps: ReadonlyMap<number, MenuApp>;
  /** The widget of each row that stands for one ("+3"). */
  widgets: ReadonlyMap<number, MenuWidget>;
  choose: (id: number | null) => void;
}

/** One part of a menu: its heading, if it has one, and its rows. */
function Part({ section, apps, widgets, choose }: PartProps) {
  return (
    <div role="group" aria-label={section.heading ?? undefined}>
      {section.heading && <div className="menu-heading">{section.heading}</div>}
      {section.items.map((item) => {
        const app = apps.get(item.id);
        const widget = widgets.get(item.id);
        if (widget) return <WidgetRow key={item.id} widget={widget} name={item.label} choose={choose} />;
        return app ? (
          <AppRow key={item.id} app={app} name={item.label} choose={choose} />
        ) : (
          <Row key={item.id} item={item} choose={choose} />
        );
      })}
    </div>
  );
}

interface RowProps {
  item: MenuItem;
  choose: (id: number | null) => void;
}

function Row({ item, choose }: RowProps) {
  return (
    <button
      type="button"
      role="menuitem"
      className="menu-row"
      aria-label={item.label}
      aria-keyshortcuts={item.hint ? item.hint.replaceAll(" + ", "+") : undefined}
      onClick={() => {
        choose(item.id);
      }}
      onPointerMove={(event) => {
        // Hover and keyboard share one highlight, as in Windows.
        if (document.activeElement !== event.currentTarget) event.currentTarget.focus();
      }}
    >
      {item.icon === "none" ? (
        <span className="menu-icon" aria-hidden="true" />
      ) : (
        <Icon name={MENU_ICONS[item.icon]} size={16} className="menu-icon" />
      )}
      <span className="menu-label">{item.label}</span>
      {item.hint && <span className="menu-hint">{item.hint}</span>}
    </button>
  );
}

interface AppRowProps {
  app: MenuApp;
  name: string;
  choose: (id: number | null) => void;
}

/**
 * An app without room in the dock, as its slot there would be: its icon,
 * the dot while it runs, wider in front, in the accent when it wants
 * attention. A right-click or the menu key opens the app's own menu.
 */
function AppRow({ app, name, choose }: AppRowProps) {
  const states = [app.running && "running", app.active && "in front", app.attention && "wants attention"];
  return (
    <button
      type="button"
      role="menuitem"
      className="menu-row"
      aria-label={[name, ...states.filter((state) => state !== false)].join(", ")}
      onClick={() => {
        choose(app.id);
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        choose(app.menu);
      }}
      onPointerMove={(event) => {
        if (document.activeElement !== event.currentTarget) event.currentTarget.focus();
      }}
    >
      {app.icon ? (
        <img className="menu-app" src={app.icon} alt="" draggable={false} />
      ) : (
        <span className="menu-app menu-app-blank" aria-hidden="true">
          {name.slice(0, 1)}
        </span>
      )}
      <span className="menu-label">{name}</span>
      {app.running && (
        <span
          className="menu-dot"
          data-active={app.active || undefined}
          data-attention={app.attention || undefined}
          aria-hidden="true"
        />
      )}
    </button>
  );
}

/**
 * A widget without room in the dock: its icon, its name and what its tile
 * says. A right-click or the menu key opens the widget's own menu. One
 * whose tile only shows is no button: the pointer lights no row there.
 */
function WidgetRow({ widget, name, choose }: { widget: MenuWidget; name: string; choose: (id: number | null) => void }) {
  // In the row's ink, but for a logo that has colours of its own.
  const inked = widget.icon.includes("currentColor");
  const common = {
    role: "menuitem",
    className: "menu-row",
    "aria-label": widget.value ? `${name}, ${widget.value}` : name,
    onContextMenu: (event: MouseEvent) => {
      event.preventDefault();
      choose(widget.menu);
    },
  };
  const children = (
    <>
      {inked ? (
        <span className="menu-icon menu-mask" style={{ maskImage: `url("${widget.icon}")` }} aria-hidden="true" />
      ) : (
        <img className="menu-icon" src={widget.icon} alt="" draggable={false} />
      )}
      <span className="menu-label menu-name">{name}</span>
      <span className="menu-label menu-value">{widget.value}</span>
    </>
  );
  if (!widget.opens) {
    return (
      <div
        {...common}
        aria-disabled="true"
        tabIndex={-1}
        onPointerMove={({ currentTarget }) => {
          if (document.activeElement !== currentTarget) currentTarget.closest<HTMLElement>("[role=menu]")?.focus({ preventScroll: true });
        }}
      >
        {children}
      </div>
    );
  }
  return (
    <button
      type="button"
      {...common}
      onClick={() => {
        choose(widget.id);
      }}
      onPointerMove={(event) => {
        if (document.activeElement !== event.currentTarget) event.currentTarget.focus();
      }}
    >
      {children}
    </button>
  );
}
