import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { Icon } from "../design/Icon";
import type { IconName } from "../design/icons";
import { lookAttributes } from "../design/look";
import type { MenuCore, MenuIcon, MenuItem, MenuSection, MenuView } from "../ipc/core";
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
  useEffect(() => {
    let active = true;
    let heard = false;
    let stop: (() => void) | undefined;
    void core
      .onMenu((next) => {
        heard = true;
        if (active) setMenu(next);
      })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    void core.getMenu().then((current) => {
      if (active && !heard) setMenu(current);
    });
    return () => {
      active = false;
      stop?.();
    };
  }, [core]);
  return menu;
}

/** Up, Down, Home and End move between rows, wrapping round. */
function moveFocus(event: KeyboardEvent<HTMLDivElement>) {
  const rows = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("[role=menuitem]")];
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
  // card itself, so the arrow keys work from the first press.
  useLayoutEffect(() => {
    const element = card.current;
    if (!menu || !element) return;
    const first = element.querySelector<HTMLButtonElement>("[role=menuitem]");
    if (menu.keyboard && first) first.focus({ focusVisible: true });
    else element.focus({ preventScroll: true });
  }, [menu]);

  useEffect(() => {
    if (!menu) return;
    let second = 0;
    const first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        void core.menuDrawn(menu.seq);
      });
    });
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
    };
  }, [core, menu]);

  if (!menu) return null;
  const choose = (id: number | null) => {
    void core.choose(menu.seq, id);
  };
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
                <Part section={block.section} choose={choose} />
              </div>
            );
          }
          return (
            <div className="menu-part menu-files" key={key} style={{ minHeight: leastHeight(block.sections, index > 0) }}>
              {divider}
              <div className="menu-scroll">
                {block.sections.map((section, at) => (
                  <Part key={String(at)} section={section} choose={choose} />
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
  choose: (id: number | null) => void;
}

/** One part of a menu: its heading, if it has one, and its rows. */
function Part({ section, choose }: PartProps) {
  return (
    <div role="group" aria-label={section.heading ?? undefined}>
      {section.heading && <div className="menu-heading">{section.heading}</div>}
      {section.items.map((item) => (
        <Row key={item.id} item={item} choose={choose} />
      ))}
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
