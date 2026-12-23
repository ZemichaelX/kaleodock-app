// Beside the usual setup, with vitest.readable.config.ts: writes down every
// face the widgets' tests draw, at every step, with its kind. So the check of
// what text is drawn on (scripts/readable.mjs) sees the paused, failed and
// empty ones too, and a state someone adds with its test is seen by itself.
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach } from "vitest";

/** One face: `kind` as the page names it, or its component where it was drawn without one. */
export interface State {
  kind: string | null;
  component: string | null;
  place: "S" | "M" | "L" | "dock";
  html: string;
}

interface Fiber {
  return: Fiber | null;
  type: unknown;
  memoizedProps: Record<string, unknown> | null;
}

const out = join(process.env.READABLE_OUT ?? ".", `${String(process.pid)}.jsonl`);
const seen = new Set<string>();

function fiberOf(element: Element): Fiber | null {
  const key = Object.keys(element).find((name) => name.startsWith("__reactFiber$"));
  return key ? (element as unknown as Record<string, Fiber>)[key] ?? null : null;
}

/** What drew it: the kind it was asked for by, and its nearest component. */
function drawnBy(element: Element): Pick<State, "kind" | "component"> {
  let component: string | null = null;
  for (let at = fiberOf(element); at; at = at.return) {
    if (typeof at.type === "function") {
      const { name } = at.type;
      if (/(?:Widget|Tile|Clock|Number|Face)$/.test(name)) component ??= name;
    }
    const props = at.memoizedProps ?? {};
    const item = (props.item ?? props.widget) as { kind?: unknown } | undefined;
    const kind = typeof at.type === "string" ? undefined : (item?.kind ?? props.kind);
    if (typeof kind === "string") return { kind, component };
  }
  return { kind: null, component };
}

function write(element: Element, place: State["place"], html: string) {
  const state: State = { ...drawnBy(element), place, html };
  const line = JSON.stringify(state);
  if (seen.has(line)) return;
  seen.add(line);
  appendFileSync(out, `${line}\n`);
}

function look() {
  for (const element of document.querySelectorAll<HTMLElement>("[data-size]")) {
    const place = element.dataset.size;
    if ((place !== "S" && place !== "M" && place !== "L") || element.parentElement?.closest("[data-size]")) continue;
    const frame = element.classList.contains("kd-widget");
    write(frame ? (element.firstElementChild ?? element) : element, place, frame ? element.innerHTML : element.outerHTML);
  }
  for (const tile of document.querySelectorAll(".tile")) {
    if (!tile.closest("[data-size]") && !tile.parentElement?.closest(".tile")) write(tile, "dock", tile.outerHTML);
  }
}

let watch: MutationObserver | undefined;

beforeEach(() => {
  watch?.disconnect();
  watch = new MutationObserver(look);
  watch.observe(document.body, { attributes: true, childList: true, subtree: true });
});

afterEach(look);
