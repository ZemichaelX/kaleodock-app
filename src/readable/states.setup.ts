// Beside the usual setup, with vitest.config.ts here: writes down every
// face the widgets' and the popups' tests draw, at every step, with its kind. So the check of
// what text is drawn on (scripts/readable.mjs) sees the paused, failed and
// empty ones too, and a state someone adds with its test is seen by itself.
import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { configure } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";

/**
 * A wait ends as soon as what it is for is there. When it gives up says how
 * fast the computer is, and by itself that is after one second, whatever
 * testTimeout says (vitest.config.ts). Four browsers measure beside these
 * tests, so none of their waits gives up sooner than this.
 */
const WAIT = 30_000;
configure({ asyncUtilTimeout: WAIT });
const { waitFor } = vi;
vi.waitFor = (look, limits) => waitFor(look, { ...(typeof limits === "object" && limits), timeout: WAIT });

/** One face: `kind` as the page names it, or its component where it was drawn without one. */
export interface State {
  kind: string | null;
  component: string | null;
  /** A "page" is a whole window of the app: only scripts/forced.mjs draws those. */
  place: "S" | "M" | "L" | "dock" | "popup" | "page";
  html: string;
  /** A popup's own classes. */
  root?: string;
}

/**
 * The popups, by the test that draws them: what the core calls each
 * (`tone::look_behind`; the license window reads nothing), and its card's classes, for a test that draws only
 * what is on it. A file that draws other things too says so: only the card
 * itself is the popup's then.
 */
const POPUPS: Record<string, readonly [kind: string, root: string, more?: "and more"]> = {
  "clock/ClockFlyout": ["panel", "cc cc-clock"],
  "control/ControlCenter": ["panel", "cc"],
  "flyout/Flyout": ["tooltip", "tooltip"],
  "language/language": ["panel", "language-list", "and more"],
  "license/LicenseWindow": ["license", "kd-lic"],
  "menu/Menu": ["menu", "menu"],
  "notifications/bell": ["panel", "note-list", "and more"],
  "notifications/notifications": ["panel", "note-list", "and more"],
  "preview/Previews": ["previews", "previews"],
  "search/Search": ["panel", "cc cc-search"],
  "settings/SettingsWindow": ["settings", "kd-set"],
  "shelf/shelf": ["panel", "shelf-flyout", "and more"],
  "switcher/Switcher": ["switcher", "switcher"],
  "tray/HiddenIcons": ["panel", "cc cc-hidden"],
};

/** The windows with no popup or widget of their own: the dock, the Island, the toast and the rest of Settings. */
const PAGES = /src\/(?:(?:dock|island|license|moments|privacy|scenes|switcher|wallpapers)\/(?!DockWidgets)\w+|notifications\/notifications)(?:\.core)?\.test/;

/** These are drawn in a page of Settings. */
const IN_SETTINGS = /src\/(?:moments|scenes|wallpapers)\//;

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
  add({ ...drawnBy(element), place, html });
}

function add(state: State) {
  const line = JSON.stringify(state);
  if (seen.has(line)) return;
  seen.add(line);
  appendFileSync(out, `${line}\n`);
}

function lookAtPopups() {
  const popup = POPUPS[/src\/(\w+\/\w+)\.test/.exec(expect.getState().testPath?.replaceAll("\\", "/") ?? "")?.[1] ?? ""];
  if (!popup) return;
  const [kind, root, more] = popup;
  const cards = [...document.querySelectorAll(`.${root.split(" ")[0] ?? ""}`)];
  for (const card of cards) add({ kind, component: null, place: "popup", html: card.innerHTML, root: card.className });
  if (cards.length > 0 || more) return;
  for (const { innerHTML: html } of document.querySelectorAll("body > div")) if (html) add({ kind, component: null, place: "popup", html, root });
}

function lookAtPages(): boolean {
  const path = expect.getState().testPath?.replaceAll("\\", "/") ?? "";
  if (!PAGES.test(path)) return false;
  const component = /src\/(.+?)(?:\.core)?\.test/.exec(path)?.[1] ?? null;
  for (const { innerHTML: html } of document.querySelectorAll("body > div")) if (html) add({ kind: null, component, place: "page", html, ...(IN_SETTINGS.test(path) && { root: "kd-set" }) });
  return !path.includes("/notifications/");
}

function look() {
  lookAtPopups();
  if (lookAtPages()) return;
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

/**
 * Every test is at the same moment and draws the same lots, so a face that
 * shows the time or an ID is the same one tomorrow.
 */
const RealDate = Date;
const THEN = new RealDate(2026, 11, 5, 21, 27, 10).getTime();
class Then extends RealDate {
  constructor(...at: [] | ConstructorParameters<DateConstructor>) {
    super(...((at.length === 0 ? [THEN] : at) as [number]));
  }
  static override now() {
    return THEN;
  }
}

// From here on, not only once a test begins: what a file of samples works out
// as it loads, such as when the PC started, belongs to the same moment.
globalThis.Date = Then as DateConstructor;

function sameLots() {
  let lots = 0;
  vi.spyOn(crypto, "randomUUID").mockImplementation(() => {
    lots += 1;
    return `4f9d2c6e-8a1b-4d37-b5e0-${lots.toString(16).padStart(12, "0")}`;
  });
}

let watch: MutationObserver | undefined;

beforeEach(() => {
  globalThis.Date = Then as DateConstructor;
  sameLots();
  watch?.disconnect();
  watch = new MutationObserver(look);
  watch.observe(document.body, { attributes: true, childList: true, subtree: true });
});

/** The test's own timers may be stopped. */
const { setImmediate: turn } = globalThis;

/**
 * React stops for others after 5 ms of work, so on a busy computer two
 * changes that belong together came one by one, with a face between them. For
 * as long as something runs in one go, no time passes.
 */
const realNow = performance.now.bind(performance);
let held: number | undefined;
performance.now = () => {
  if (held === undefined) {
    held = realNow();
    turn(() => {
      held = undefined;
    });
  }
  return held;
};

/**
 * What a test's last step set off is drawn too, before the clean-up: some
 * end as soon as they have seen enough, and whether the rest still came was
 * chance.
 */
afterEach(async () => {
  for (let quiet = 0, turns = 0; quiet < 3 && turns < 60; turns += 1) {
    const before = document.body.innerHTML;
    await vi.dynamicImportSettled();
    await new Promise((done) => turn(done));
    quiet = before === document.body.innerHTML ? quiet + 1 : 0;
  }
  look();
});
