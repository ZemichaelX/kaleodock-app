// The "+3" tile: the pinned widgets the dock has no room for. Their tiles
// are still in the page, not drawn, so the list shows what each says and a
// press on its row is a press on its tile.
import { useEffect, useMemo, useRef, useState } from "react";
import { Icon, iconImage } from "../design/Icon";
import type { IconName } from "../design/icons";
import type { HiddenWidget, WidgetKind } from "../ipc/bindings";
import type { DockWidgetsCore } from "../ipc/core";
import { nameOf } from "../widgets/names";
import { anchorOf } from "./anchor";
import { useEditing } from "./editing";

interface Pinned {
  id: number;
  kind: WidgetKind;
}

/** For the tiles whose glyph is drawn, not an icon: a ring, a dial, a dot, files. */
const ICONS: Partial<Record<WidgetKind, IconName>> = {
  analogClock: "clock",
  clock: "clock",
  focus: "target",
  stopwatch: "timer",
  liveTimer: "broadcast",
  waveform: "music",
  nowPlaying: "music",
  recording: "video",
  exportProgress: "upload",
  fileShelf: "file",
  devServers: "monitor",
  buildStatus: "check-circle",
};

/** The icon of a tile, as an image: its own, or a service's logo. */
export function iconOf(tile: Element | null, kind: WidgetKind): string {
  const fixed = ICONS[kind];
  if (fixed) return iconImage(fixed);
  const drawn = [...(tile?.querySelectorAll<SVGElement>(".kd-icon, .kd-on-logo") ?? [])].find((one) => {
    // Not one of a button in the tile (Play).
    const button = one.closest("button");
    return !button || button === tile;
  });
  if (!drawn) return iconImage("more-horizontal");
  const name = drawn.dataset.icon;
  return name ? iconImage(name as IconName) : `data:image/svg+xml,${encodeURIComponent(new XMLSerializer().serializeToString(standingAlone(drawn)))}`;
}

/**
 * The sign with its colours written out: as an image it knows none of the
 * page's variables and classes. What is in the ink stays `currentColor`,
 * so the row draws it in its own (menu/Menu.tsx).
 */
function standingAlone(drawn: SVGElement): Node {
  const copy = drawn.cloneNode(true) as SVGElement;
  const copies = [copy, ...copy.querySelectorAll("*")];
  for (const [at, one] of [drawn, ...drawn.querySelectorAll("*")].entries()) {
    const style = getComputedStyle(one);
    for (const part of ["fill", "stroke"] as const) {
      const paint = style[part];
      if (!paint || one.getAttribute(part) === "currentColor") continue;
      copies[at]?.setAttribute(part, paint.toLowerCase() === "currentcolor" || paint === style.color ? "currentColor" : paint);
    }
  }
  return copy;
}

/** The text without the marks a small tile breaks its lines by (side.ts). */
const plain = (text: string | null) => (text ?? "").replaceAll("\u200b", "").replaceAll("\u2011", "-").trim();

/** What a part of a tile says: its lines with a comma between them. */
function words(part: Element): string {
  const lines = [...part.children].map((line) => plain(line.textContent)).filter(Boolean);
  const all = plain(part.textContent);
  // A figure and its unit are one word; a title over its artist are two.
  return lines.length > 1 && lines.join("") === all ? lines.join(", ") : all;
}

/** Says something of its own ("London", "3 events"), and isn't the unit of what stands before it ("USD", "to review"). */
const ownFact = (part: string) => /^[\p{Lu}\d+:]/u.test(part) && (part.length > 5 || /[\s\d]/.test(part));

/** What a widget's tile says, without the name the row has already. */
export function valueOf(tile: Element | null, name: string): string {
  if (!tile) return "";
  const parts = [...tile.children].filter((part) => !part.matches("svg, img, button, [aria-hidden]"));
  // What only a small tile says is short for what stands there on a wide one.
  const wide = parts.filter((part) => !part.matches("[data-small]"));
  const inName = new Set(name.toLowerCase().split(" "));
  let value = "";
  for (const said of (wide.some((part) => plain(part.textContent)) ? wide : parts).map(words)) {
    if (!said || value.includes(said) || inName.has(said.toLowerCase())) continue;
    value += value ? `${ownFact(said) && !/[.,?]$/.test(value) ? "," : ""} ${said}` : said;
  }
  if (value) return value;
  // Drawn alone: its colours, its buttons. What Narrator reads, without the
  // name and what a press does.
  const [first = "", ...rest] = (tile.getAttribute("aria-label")?.split(". ")[0] ?? "").split(", ");
  return first.toLowerCase().includes(name.toLowerCase()) ? rest.join(", ") : "";
}

function rowsOf(group: Element | null, widgets: readonly Pinned[]): HiddenWidget[] {
  return widgets.map(({ id, kind }) => {
    const tile = group?.querySelector(`:scope > [data-widget-id="${String(id)}"]`) ?? null;
    const name = nameOf(kind);
    // A tile without a press is no button (DockWidgets.tsx).
    return { id, name, icon: iconOf(tile, kind), value: valueOf(tile, name), opens: tile?.matches("button") ?? false };
  });
}

/**
 * Stands after the last widget there is room for and says how many there
 * is none for ("+3"). The dock's layout (Apps.tsx) shows it once a tile
 * gives way, and counts its room before the number is there.
 */
export function MoreWidgets({ widgets, core }: { widgets: readonly Pinned[]; core: DockWidgetsCore }) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const names = useMemo(() => widgets.map(({ kind }) => nameOf(kind)).join(", "), [widgets]);

  // The list follows the tiles while it is open, and only then.
  useEffect(() => {
    const group = button.current?.parentElement;
    if (!open || !group) return undefined;
    let last = "";
    const report = () => {
      const rows = rowsOf(group, widgets);
      const now = JSON.stringify(rows);
      if (now === last) return;
      last = now;
      void core.reportMoreWidgets(rows);
    };
    report();
    const observer = new MutationObserver(report);
    observer.observe(group, { subtree: true, childList: true, characterData: true, attributeFilter: ["aria-label", "data-icon"] });
    return () => {
      observer.disconnect();
    };
  }, [open, widgets, core]);

  const press = async (keyboard: boolean) => {
    const tile = button.current;
    const group = tile?.parentElement;
    if (!tile || !group) return;
    const anchor = anchorOf(tile);
    setOpen(true);
    const choice = await core.openMoreWidgets(rowsOf(group, widgets), anchor, keyboard);
    setOpen(false);
    if (choice?.menu) void core.openMenu(choice.id, anchor, keyboard);
    else if (choice) group.querySelector<HTMLElement>(`:scope > [data-widget-id="${String(choice.id)}"]`)?.click();
  };

  return (
    <button
      ref={button}
      type="button"
      className="tile dock-w dock-more"
      inert={useEditing() !== null}
      hidden={widgets.length === 0}
      data-opener="moreWidgets"
      aria-haspopup="menu"
      aria-label={`More widgets, ${String(widgets.length)}: ${names}`}
      title={names}
      onClick={(event) => {
        void press(event.detail === 0);
      }}
    >
      {widgets.length > 0 && (
        <>
          <Icon name="more-horizontal" />
          <span className="dock-w-figure">{`+${String(widgets.length)}`}</span>
        </>
      )}
    </button>
  );
}
