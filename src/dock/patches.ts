// The soft patch right behind a text of the dock where something lies behind
// the dock: a window, or the name of a desktop icon (KD-479, KD-499). The
// core says which of the texts have one and in what colour, the one the bar
// itself shows at that place (kaleo_core::glass::Patch); this says where the
// texts are and draws the patches under them. One on bare glass (KD-484) can
// be seen, so it isn't soft but looks as the dock's tiles do: the tray from
// the arrow to the clock is one, search one of its own.
import { useLayoutEffect } from "react";
import type { RefObject } from "react";
import type { DockPatches, DockTextKind, DockTexts, PatchView } from "../ipc/bindings";
import { zoomOf } from "./useWidgetDrag";
import "./patches.css";

export interface PatchCore {
  /** Says where the texts are; what stands behind each comes back. */
  reportTexts: (texts: DockTexts) => Promise<DockPatches>;
  onPatches: (listener: (patches: DockPatches) => void) => Promise<() => void>;
}

/**
 * What has a text or a sign in the ink: the search button, "More apps", the
 * arrow and the tiles; the letter of another app's icon without a picture;
 * and Start, which stands on words as they do. An app's own picture needs
 * nothing behind it.
 */
const TEXTS = ".app-start, .app-search, .app-more, .overflow, .mirror:has(> .mirror-blank), .tile";
/** Such a letter: on bare glass it has a square of its own and no tile (patches.css). */
const LETTER = ".mirror";
/** Signs alone, in a slot bigger than they are: their patch is as wide as it. */
const SIGN = ".app, .overflow";
/** A tile is 40 px high in the M dock, an app's slot 44 (Apps.css). */
const TILE_IN_SLOT = 40 / 44;
/** So far a patch is thinner at its rim (patches.css). */
const SOFT = 4;

/** What is drawn behind each slot of the dock, the newest. */
const behindSlot = new WeakMap<Element, HTMLElement[]>();

/**
 * Magnify has moved and grown `slot` (dock/magnify.ts): what is behind its
 * sign goes along, or the sign would stand half off it (KD-521).
 */
export function follow(slot: HTMLElement): void {
  const behind = behindSlot.get(slot);
  if (!behind) return;
  const grown = slot.querySelector<HTMLElement>("[data-art]")?.style.transform ?? "";
  const drawn = `${slot.style.transform} ${grown}`.trim();
  for (const patch of behind) patch.style.transform = drawn;
}

/** Whether there are words in it now: as icons the tray's tiles hide theirs. */
function hasWords(element: HTMLElement): boolean {
  return [...element.childNodes].some((node) =>
    node instanceof HTMLElement
      ? getComputedStyle(node).display !== "none" && hasWords(node)
      : node.nodeType === Node.TEXT_NODE && !!node.textContent?.trim(),
  );
}

/** What it is, which says how strong its patch has to be. */
function kindOf(element: HTMLElement): DockTextKind {
  if (element.matches(".app-start")) return "start";
  if (element.matches(".dock-w")) return "widget";
  return hasWords(element) ? "own" : "sign";
}

interface Place {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * Where `element` rests in `glass`, in CSS px. Not where it is drawn: the
 * dock slides, an icon grows and a tile is dragged, and what is behind the
 * resting place is what counts. An offset is in the element's own px, before
 * its zoom.
 */
function placeIn(glass: HTMLElement, element: HTMLElement): Place {
  let left = 0;
  let top = 0;
  for (let at: HTMLElement | null = element; at && at !== glass; at = at.offsetParent as HTMLElement | null) {
    left += at.offsetLeft * zoomOf(at);
    top += at.offsetTop * zoomOf(at);
    const over = at.offsetParent;
    // An offset is from inside the border.
    if (over && over !== glass) {
      left += over.clientLeft * zoomOf(over);
      top += over.clientTop * zoomOf(over);
    }
  }
  const zoom = zoomOf(element);
  return { left, top, width: element.offsetWidth * zoom, height: element.offsetHeight * zoom };
}

/** Whether a tile is drawn there anyway: the tray's are bare as icons. */
function isTile(element: HTMLElement): boolean {
  const { backgroundColor } = getComputedStyle(element);
  return element.matches(".tile") && backgroundColor !== "transparent" && !backgroundColor.endsWith(", 0)");
}

interface Text {
  element: HTMLElement;
  place: Place;
}

/** What is drawn as a tile, for one text or for those of the tray that stand
    beside each other with no tile of their own. */
interface Tile {
  place: Place;
  round: number;
  /** The one text it is for, where it isn't the tray's. */
  element?: HTMLElement;
  /** Drawn there anyway: only made denser. */
  own: boolean;
}

/** The tiles behind `texts`, which are in the dock's order. */
function tilesOf(texts: readonly Text[], side: boolean): Tile[] {
  const roundOf = (element: HTMLElement) => (parseFloat(getComputedStyle(element).borderTopLeftRadius) || 0) * zoomOf(element);
  const tiles: Tile[] = [];
  /** The tray's texts beside each other. */
  let row: Text[] = [];
  const end = () => {
    const [first, last] = [row[0], row[row.length - 1]];
    if (first && last) {
      const across = ({ width, height }: Place) => (side ? width : height);
      const along = ({ width, height }: Place) => (side ? height : width);
      const thick = Math.max(...row.map(({ place }) => across(place)));
      // A sign in a narrow slot, as the arrow, has as much beside it at an
      // end as the others.
      const more = (place: Place) => Math.max(0, (thick - along(place)) / 2);
      const from = side ? first.place.top : first.place.left;
      const to = side ? last.place.top : last.place.left;
      const start = from - more(first.place);
      const length = to + along(last.place) + more(last.place) - start;
      const at = Math.min(...row.map(({ place }) => (side ? place.left : place.top)));
      const round = Math.max(...row.map(({ element }) => (element.matches(".tile") ? roundOf(element) : 0)));
      tiles.push({
        place: side ? { left: at, top: start, width: thick, height: length } : { left: start, top: at, width: length, height: thick },
        round: round || thick / 2,
        own: false,
      });
    }
    row = [];
  };
  for (const text of texts) {
    const { element, place } = text;
    if (isTile(element)) {
      end();
      tiles.push({ place, round: roundOf(element), own: true });
    } else if (element.closest(".tray")) {
      row.push(text);
    } else {
      end();
      // Search and "More apps": round, and as high as the tiles.
      const size = Math.min(place.width, place.height) * TILE_IN_SLOT;
      tiles.push({
        place: { left: place.left + (place.width - size) / 2, top: place.top + (place.height - size) / 2, width: size, height: size },
        round: size / 2,
        element,
        own: false,
      });
    }
  }
  end();
  return tiles;
}

const same = (one: Place | undefined, other: Place) =>
  one?.left === other.left && one.top === other.top && one.width === other.width && one.height === other.height;

/** Whether `one` goes along the dock from before `other` to past it. */
const holds = (one: Place, other: Place, side: boolean) =>
  side
    ? one.top <= other.top && other.top + other.height <= one.top + one.height
    : one.left <= other.left && other.left + other.width <= one.left + one.width;

/** Keeps the patches of the dock `glass` in `layer`. Ends with what it returns. */
export function drawPatches(core: PatchCore, glass: HTMLElement, layer: HTMLElement, side: boolean): () => void {
  let nth = 0;
  let texts: Text[] = [];
  /** What the core said last of each. */
  let said = new Map<HTMLElement, PatchView>();
  /** All of that, and the tone it is for. The page hears of its own tone in
      another message (glass/follow.ts), before or after this one. */
  let answer: { tone: string; views: typeof said } = { tone: "", views: said };
  const root = glass.ownerDocument.documentElement;
  /** The newest that was heard (`DockPatches.turn`). */
  let turn = 0;
  const drawn = new Map<HTMLElement, HTMLElement>();
  let ended = false;

  /** Behind the texts that need it on bare glass. */
  let tiles: HTMLElement[] = [];
  /** The slots with something behind them that goes along. */
  let slots = new Map<HTMLElement, HTMLElement[]>();
  const goesWith = (element: HTMLElement, patch: HTMLElement) => {
    const slot = element.closest<HTMLElement>("[data-slot]");
    if (slot) slots.set(slot, [...(slots.get(slot) ?? []), patch]);
  };

  /** The texts with something of ours behind them. */
  let helped = new Set<HTMLElement>();

  const drawTiles = () => {
    for (const tile of tiles) tile.remove();
    const tiled = texts.filter(({ element }) => !element.matches(LETTER));
    const views = tiled.map(({ element }) => said.get(element));
    const view = views.find((one) => one?.tile);
    // The tray is one: as soon as one text in it needs help, all have it.
    const tray = tiled.some(({ element }, at) => views[at]?.tile && element.closest(".tray"));
    if (!view) {
      layer.removeAttribute("data-tray");
      layer.removeAttribute("data-letters");
      tiles = [];
      return [];
    }
    const behind = tiled.filter(({ element }, at) => (element.closest(".tray") ? tray : views[at]?.tile));
    const places = tilesOf(behind, side);
    // Other apps' icons stand on the tray's tile, or between tiles of their
    // own on the bare glass.
    const mirrors = glass.querySelector<HTMLElement>(".mirrors");
    const icons = mirrors && placeIn(glass, mirrors);
    const under = places.some(({ place, own, element }) => !own && !element && (!icons || holds(place, icons, side)));
    layer.toggleAttribute("data-tray", under);
    layer.toggleAttribute("data-letters", tray && !under);
    glass.style.setProperty("--kd-patch-share", `${String(view.denser)}%`);
    tiles = places.map(({ place, round, element, own }) => {
      const tile = glass.ownerDocument.createElement("i");
      tile.setAttribute("data-tile", own ? "own" : "");
      for (const [name, value] of Object.entries({ ...place, "border-radius": round })) tile.style.setProperty(name, `${String(value)}px`);
      tile.style.setProperty("--kd-patch-share", `${String(view.denser)}%`);
      if (element) goesWith(element, tile);
      return tile;
    });
    // Over the soft ones: a name's patch in the tray is seen through its tile.
    layer.append(...tiles);
    return behind.map(({ element }) => element);
  };

  /** How far the patch of a text goes on towards the next one's: in one tile
      they are one, or the name behind it shows between them. */
  const reach = (at: number, step: 1 | -1) => {
    const [one, other] = [texts[at], texts[at + step]];
    if (!one || !other) return 0;
    const covered = ({ element }: Text) => {
      const view = said.get(element);
      return !!element.closest(".tray") && !element.matches(LETTER) && !isTile(element) && view?.strength === 100 && view.tile;
    };
    if (!covered(one) || !covered(other)) return 0;
    const [first, last] = step > 0 ? [one.place, other.place] : [other.place, one.place];
    const gap = side ? last.top - first.top - first.height : last.left - first.left - first.width;
    return Math.max(0, gap / 2) + SOFT;
  };

  const draw = () => {
    const was = slots;
    slots = new Map();
    // For the other tone they'd hide the texts: none until the two fit.
    said = answer.tone === (root.dataset.tone ?? "auto") ? answer.views : new Map<HTMLElement, PatchView>();
    for (const [element, patch] of drawn) {
      if (said.get(element)?.strength && texts.some((text) => text.element === element)) continue;
      patch.remove();
      drawn.delete(element);
    }
    const scale = window.devicePixelRatio;
    for (const [at, { element, place }] of texts.entries()) {
      const view = said.get(element);
      if (!view?.strength) continue;
      let patch = drawn.get(element);
      if (!patch) {
        patch = glass.ownerDocument.createElement("i");
        drawn.set(element, patch);
        layer.append(patch);
      }
      patch.toggleAttribute("data-sign", element.matches(SIGN));
      const [before, after] = [reach(at, -1), reach(at, 1)];
      const styles = {
        left: `${String(place.left - (side ? 0 : before))}px`,
        top: `${String(place.top - view.up / scale - (side ? before : 0))}px`,
        width: `${String(place.width + (side ? 0 : before + after))}px`,
        height: `${String(place.height + (view.up + view.down) / scale + (side ? before + after : 0))}px`,
        opacity: String(view.strength / 100),
      };
      for (const [name, value] of Object.entries(styles)) patch.style.setProperty(name, value);
      view.colours.forEach((colour, step) => {
        patch.style.setProperty(`--kd-patch-${String(step + 1)}`, colour);
      });
      patch.toggleAttribute("data-before", before > 0);
      patch.toggleAttribute("data-after", after > 0);
      patch.toggleAttribute("data-reaches", view.up > 0 || view.down > 0);
      goesWith(element, patch);
    }
    const now = new Set([...drawn.keys(), ...drawTiles()]);
    for (const slot of was.keys()) if (!slots.has(slot)) behindSlot.delete(slot);
    for (const [slot, behind] of slots) {
      behindSlot.set(slot, behind);
      // One that comes while its slot is magnified.
      follow(slot);
    }
    for (const element of helped) {
      if (now.has(element)) continue;
      element.removeAttribute("data-help");
      element.removeAttribute("data-backed");
    }
    for (const element of now) {
      element.setAttribute("data-help", "");
      element.setAttribute("data-backed", "");
    }
    helped = now;
  };

  const hear = (patches: DockPatches) => {
    // Of the texts as they were: the answer for these is on its way.
    if (ended || patches.nth !== nth) return;
    // The answer to an own report can come after the event of a later change.
    if ((patches.turn ?? 0) < turn) return;
    turn = patches.turn ?? 0;
    const views = new Map(texts.flatMap(({ element }, at) => (patches.patches[at] ? [[element, patches.patches[at]]] : [])));
    answer = { tone: patches.tone ?? "auto", views };
    draw();
  };

  const measure = () => {
    if (ended) return;
    const now = [...glass.querySelectorAll<HTMLElement>(TEXTS)]
      .map((element) => ({ element, place: placeIn(glass, element) }))
      .filter(({ place }) => place.width > 1 && place.height > 1);
    if (now.length === texts.length && now.every(({ element, place }, at) => texts[at]?.element === element && same(texts[at].place, place)))
      return;
    texts = now;
    nth += 1;
    draw();
    const scale = window.devicePixelRatio;
    // From the glass's own corner; an offset is from inside its border.
    const px = (length: number, border: number) => Math.round((length + border) * scale);
    const boxes = now.map(({ place }): [number, number, number, number] => [
      px(place.left, glass.clientLeft),
      px(place.top, glass.clientTop),
      px(place.left + place.width, glass.clientLeft),
      px(place.top + place.height, glass.clientTop),
    ]);
    void core.reportTexts({ nth, side, scale, boxes, kinds: now.map(({ element }) => kindOf(element)) }).then(hear, () => undefined);
  };

  const sizes = new ResizeObserver(measure);
  let watched = new Set<Element>();
  const watch = () => {
    const now = new Set<Element>([glass, ...glass.children, ...glass.querySelectorAll(TEXTS)]);
    now.delete(layer);
    for (const element of now) if (!watched.has(element)) sizes.observe(element);
    for (const element of watched) if (!now.has(element)) sizes.unobserve(element);
    watched = now;
    measure();
  };
  const children = new MutationObserver(watch);
  const tones = new MutationObserver(draw);
  let stop: (() => void) | undefined;
  // Listens first, so that no change between the two is missed.
  void core.onPatches(hear).then((end) => {
    if (ended) {
      end();
      return;
    }
    stop = end;
    watch();
    children.observe(glass, { childList: true, subtree: true });
    tones.observe(root, { attributeFilter: ["data-tone"] });
  });

  return () => {
    ended = true;
    stop?.();
    sizes.disconnect();
    children.disconnect();
    tones.disconnect();
    texts = [];
    draw();
  };
}

/** The layer the patches are drawn in is the glass's own first child (`.dock-patches`). */
export function usePatches(core: PatchCore, glass: RefObject<HTMLElement | null>, layer: RefObject<HTMLElement | null>, side: boolean) {
  useLayoutEffect(
    () => (glass.current && layer.current ? drawPatches(core, glass.current, layer.current, side) : undefined),
    [core, glass, layer, side],
  );
}
