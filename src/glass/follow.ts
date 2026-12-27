// The glass the user picked, on a page's root: `data-glass` (Prism, Frost or
// Solid; Clear is none), `data-asked` when they picked the tone too, and on
// the pages over the wallpaper (the dock; the widgets; the Island and the
// toast) Frost's blurred wallpaper as custom properties. The dock also gets
// its own tone (`data-tone`), how much guard it needs (`data-guarded`,
// `--kd-guard`) and how much help its texts do (`data-help`, `--kd-help`,
// styles/legible.css). The rules that use them are in styles/glass.css. Each
// widget and popup, the Island and the
// toast are told their own guard, and Windows blurs behind a popup, so it
// needs no picture.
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

/**
 * How long the dock's page draws nothing for want of its look and its place.
 * Until the core has said where the glass stands in the window the page only
 * guesses, and the dock jumped 100 to 200 ms after it came (KD-560). Windows' own
 * taskbar is there until it has drawn (dock/useDrawnOnScreen.ts), so nobody
 * is without one, however long it takes.
 */
export const WAITS_MS = 1000;

/**
 * And how long while the core reads the wallpaper's picture for the first
 * time ever: that took 2.7 s, and the dock came Light and milky and turned
 * Dark 0.9 s later (KD-561). The core says so only with Windows' taskbar there.
 */
export const READS_MS = 4000;

/** Whether the dock's page still waits for them (dock/Dock.css). */
export function dockWaits(root: HTMLElement = document.documentElement): boolean {
  return root.hasAttribute("data-waits");
}

/** The pages whose dock has its place, and what to do once it has. */
const placed = new WeakSet<HTMLElement>();
const oncePlaced = new WeakMap<HTMLElement, () => void>();

/** The dock's page knows where its glass stands. */
export function dockPlaced(root: HTMLElement = document.documentElement): void {
  if (placed.has(root)) return;
  placed.add(root);
  oncePlaced.get(root)?.();
}

/** Has the page wait until its look and its place are known, once: it never goes again. */
function waiting(root: HTMLElement): (waits: boolean, reads: boolean) => void {
  const began = performance.now();
  let over = false;
  let looks = false;
  let late: number | undefined;
  const end = () => {
    over = true;
    window.clearTimeout(late);
    root.removeAttribute("data-waits");
  };
  oncePlaced.set(root, () => {
    if (looks && !over) end();
  });
  return (waits, reads) => {
    if (over) return;
    looks = !waits;
    if (looks && placed.has(root)) {
      end();
      return;
    }
    root.setAttribute("data-waits", "");
    window.clearTimeout(late);
    late = window.setTimeout(end, Math.max(0, began + (reads ? READS_MS : WAITS_MS) - performance.now()));
  };
}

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
 * the wallpaper: the dock, the widgets, something that moves over the desk,
 * or neither.
 */
export async function followGlass(
  source: GlassSource,
  { over }: { over: "dock" | "widgets" | "desk" | null },
  root: HTMLElement = document.documentElement,
): Promise<void> {
  const seen = { event: false };
  let shown = 0;
  let asked = 0;
  const wait = waiting(root);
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
    if (over === "dock") {
      // The pages share one colour scheme, the desk's: any window of ours
      // that is made sets it for all of them. The dock's own tone, which can
      // be the other one, is said here, with the guard that goes with it.
      const own = glass.dockTone === "light" || glass.dockTone === "dark";
      set(root, "data-tone", own ? (glass.dockTone ?? false) : false);
      const percent = (attribute: string, name: string, value: number) => {
        set(root, attribute, value > 0);
        if (value > 0) root.style.setProperty(name, `${String(value)}%`);
        else root.style.removeProperty(name);
      };
      percent("data-guarded", "--kd-guard", glass.guardDock);
      percent("data-help", "--kd-help", glass.helpDock ?? 0);
      // Last: it shows with all of the above.
      wait(glass.dockWaits ?? false, glass.dockReads ?? false);
    }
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
