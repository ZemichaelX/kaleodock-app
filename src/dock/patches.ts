// The soft patch right behind a text of the dock where something lies behind
// the dock: a window, or the name of a desktop icon (KD-479, KD-499). The
// core says which of the texts have one and in what colour, the one the bar
// itself shows at that place (kaleo_core::glass::Patch); this says where the
// texts are and draws the patches under them.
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
 * arrow and the tiles; and Start, which stands on words as they do. An app's
 * own picture needs nothing behind it.
 */
const TEXTS = ".app-start, .app-search, .app-more, .overflow, .tile";
/** Signs alone, in a slot bigger than they are: their patch is as wide as it. */
const SIGN = ".app, .overflow";

/** What it is, which says how strong it has to be on an icon's picture. */
function kindOf(element: HTMLElement): DockTextKind {
  if (element.matches(".app-start")) return "start";
  if (element.matches(".dock-w")) return "widget";
  return element.textContent.trim() ? "own" : "sign";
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

const same = (one: Place | undefined, other: Place) =>
  one?.left === other.left && one.top === other.top && one.width === other.width && one.height === other.height;

/** Keeps the patches of the dock `glass` in `layer`. Ends with what it returns. */
export function drawPatches(core: PatchCore, glass: HTMLElement, layer: HTMLElement, side: boolean): () => void {
  let nth = 0;
  let texts: { element: HTMLElement; place: Place }[] = [];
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

  const draw = () => {
    // For the other tone they'd hide the texts: none until the two fit.
    said = answer.tone === (root.dataset.tone ?? "auto") ? answer.views : new Map<HTMLElement, PatchView>();
    for (const [element, patch] of drawn) {
      if (said.has(element) && texts.some((text) => text.element === element)) continue;
      patch.remove();
      drawn.delete(element);
      element.removeAttribute("data-help");
      element.removeAttribute("data-backed");
    }
    const scale = window.devicePixelRatio;
    for (const { element, place } of texts) {
      const view = said.get(element);
      if (!view) continue;
      let patch = drawn.get(element);
      if (!patch) {
        patch = glass.ownerDocument.createElement("i");
        drawn.set(element, patch);
        layer.append(patch);
        element.setAttribute("data-help", "");
        element.setAttribute("data-backed", "");
      }
      patch.toggleAttribute("data-sign", element.matches(SIGN));
      const styles = {
        left: `${String(place.left)}px`,
        top: `${String(place.top - view.up / scale)}px`,
        width: `${String(place.width)}px`,
        height: `${String(place.height + (view.up + view.down) / scale)}px`,
        opacity: String(view.strength / 100),
      };
      for (const [name, value] of Object.entries(styles)) patch.style.setProperty(name, value);
      view.colours.forEach((colour, step) => {
        patch.style.setProperty(`--kd-patch-${String(step + 1)}`, colour);
      });
      patch.toggleAttribute("data-reaches", view.up > 0 || view.down > 0);
    }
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
