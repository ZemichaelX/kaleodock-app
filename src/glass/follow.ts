// The glass the user picked, on a page's root: `data-glass` (Prism, Frost or
// Solid; Clear is none), `data-asked` when they picked the tone too, and on
// the pages over the wallpaper (the dock; the Island, the widgets and the
// toast) `data-guard` and Frost's blurred wallpaper as custom properties.
// The rules that use them are in styles/glass.css. A popup reads what is
// behind it for itself, so it gets no guard from here, and Windows blurs
// behind it, so it needs no picture.
import type { FrostView, GlassView } from "../ipc/bindings";

/** Where the glass comes from: the core, or a fake in tests. */
export interface GlassSource {
  readGlass: () => Promise<GlassView>;
  onGlass: (listener: (glass: GlassView) => void) => Promise<() => void>;
  readFrost: () => Promise<FrostView | null>;
}

const FROST = ["url", "size", "left", "top", "tint"] as const;

/** How long the window holds still before its place is asked again. */
const SETTLED_MS = 100;

function set(root: HTMLElement, name: string, value: string | boolean) {
  if (value === false) root.removeAttribute(name);
  else root.setAttribute(name, value === true ? "" : value);
}

function showFrost(root: HTMLElement, frost: FrostView | null) {
  if (!frost) {
    for (const name of FROST) root.style.removeProperty(`--kd-frost-${name}`);
    return;
  }
  // A number that isn't one arrives as null.
  const px = (value: number | null) => `${String(value ?? 0)}px`;
  const values: Record<(typeof FROST)[number], string> = {
    url: `url("${frost.url}")`,
    size: `${px(frost.width)} ${px(frost.height)}`,
    left: px(frost.left),
    top: px(frost.top),
    tint: `rgb(${frost.tint.join(" ")})`,
  };
  for (const name of FROST) root.style.setProperty(`--kd-frost-${name}`, values[name]);
}

/**
 * Keeps `root` in step with the glass. Listens first and then asks, so a
 * change while the page starts is never missed. `over`: what the page is to
 * the wallpaper: the dock, something anywhere on the desk, or neither.
 */
export async function followGlass(
  source: GlassSource,
  { over }: { over: "dock" | "desk" | null },
  root: HTMLElement = document.documentElement,
): Promise<void> {
  const seen = { event: false };
  let shown = 0;
  let asked = 0;
  const readFrost = async () => {
    asked += 1;
    const mine = asked;
    const frost = shown ? await source.readFrost().catch(() => null) : null;
    // A later question has the newer answer.
    if (mine === asked) showFrost(root, frost);
  };
  const apply = (glass: GlassView) => {
    set(root, "data-glass", glass.style === "clear" ? false : glass.style);
    set(root, "data-asked", glass.asked);
    if (!over) return;
    set(root, "data-guard", over === "dock" ? glass.guardDock : glass.guardDesk);
    if (glass.frost === shown) return;
    shown = glass.frost;
    void readFrost();
  };
  await source.onGlass((glass) => {
    seen.event = true;
    apply(glass);
  });
  if (over) {
    // The window was sized to another screen or edge: the picture is placed
    // again.
    let settling: number | undefined;
    window.addEventListener("resize", () => {
      if (!shown) return;
      window.clearTimeout(settling);
      settling = window.setTimeout(() => void readFrost(), SETTLED_MS);
    });
  }
  const answer = await source.readGlass();
  if (!seen.event) apply(answer);
}
