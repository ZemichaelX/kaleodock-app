// What Start search shows for a query (Figma 689:64611), as data: the
// groups of rows, the details beside the row that is chosen, and what
// Enter does. Kept apart from the page so it is tested on its own.
import type {
  SearchApp,
  SearchCalc,
  SearchChoice,
  SearchResults,
  SearchWindowHit,
} from "../ipc/core";
import type { IconName } from "../design/icons";

/** One row of the results: an app, a window or a calculation. */
export type Item =
  | { kind: "calc"; id: string; calc: SearchCalc }
  | { kind: "app"; id: string; app: SearchApp }
  | { kind: "window"; id: string; hit: SearchWindowHit };

export interface Group {
  label: string;
  items: Item[];
}

/** What the panel shows: the pinned apps, every app, the results, or none. */
export type View =
  | { kind: "pinned"; items: Item[] }
  | { kind: "results"; groups: Group[]; all: boolean }
  | { kind: "none"; query: string };

const appItem = (app: SearchApp): Item => ({
  kind: "app",
  id: `app:${app.id}`,
  app,
});
const windowItem = (hit: SearchWindowHit): Item => ({
  kind: "window",
  id: `window:${hit.window.id}`,
  hit,
});

/** The rows in order, as the arrow keys go through them. */
export function itemsOf(view: View): Item[] {
  if (view.kind === "pinned") return view.items;
  if (view.kind === "results")
    return view.groups.flatMap((group) => group.items);
  return [];
}

/**
 * The view for `results`: with no query the pinned apps (or with `all`
 * every app A to Z); else "Best match" (a calculation first, then the
 * best app, then the best window), then the other apps and the windows
 * found by their title; "No results" when nothing is found.
 */
export function viewOf(results: SearchResults, all: boolean): View {
  if (results.query.trim() === "") {
    const items = results.apps.map(appItem);
    return all
      ? { kind: "results", groups: [{ label: "All apps", items }], all: true }
      : { kind: "pinned", items };
  }
  const apps = results.apps.map(appItem);
  const windows = results.windows.map(windowItem);
  const calc: Item[] = results.calc
    ? [{ kind: "calc", id: "calc", calc: results.calc }]
    : [];
  const best = calc[0] ?? apps.shift() ?? windows.shift();
  if (!best) return { kind: "none", query: results.query.trim() };
  const groups: Group[] = [{ label: "Best match", items: [best] }];
  if (apps.length > 0) groups.push({ label: "Apps", items: apps });
  if (windows.length > 0) groups.push({ label: "Windows", items: windows });
  return { kind: "results", groups, all: false };
}

/** "1 window" or "3 windows". */
export function windowCount(count: number): string {
  return count === 1 ? "1 window" : `${String(count)} windows`;
}

/** The row's two lines: its name and what it is. */
export function linesOf(item: Item): { title: string; detail: string } {
  switch (item.kind) {
    case "calc":
      return { title: `= ${item.calc.result}`, detail: "Calculation" };
    case "app":
      return { title: item.app.name, detail: "App" };
    case "window":
      return {
        title: item.hit.window.title || item.hit.app,
        detail: `${item.hit.app} window`,
      };
  }
}

/** What Narrator reads for the row. */
export function labelOf(item: Item): string {
  const { title, detail } = linesOf(item);
  if (item.kind === "calc") return `${item.calc.result}, ${detail}`;
  if (item.kind === "app" && item.app.windows.length > 0) {
    return `${title}, ${detail}, ${windowCount(item.app.windows.length)}`;
  }
  return `${title}, ${detail}`;
}

/** What Enter on the row does. */
export function primaryOf(item: Item): SearchChoice {
  switch (item.kind) {
    case "calc":
      return { kind: "copy", text: item.calc.copy };
    case "app":
      return { kind: "open", id: item.app.id };
    case "window":
      return { kind: "window", id: item.hit.window.id };
  }
}

/** An action in the details (Figma 689:65104): what it says and does. */
export interface Action {
  id: string;
  label: string;
  icon: IconName;
  choice: SearchChoice;
  /** The accent button: what Enter does. */
  primary: boolean;
}

/** The actions beside the row. A running app lists its windows instead of Open. */
export function actionsOf(item: Item): Action[] {
  if (item.kind === "calc") {
    return [
      {
        id: "copy",
        label: "Copy result",
        icon: "copy",
        choice: primaryOf(item),
        primary: true,
      },
    ];
  }
  if (item.kind === "window") {
    return [
      {
        id: "switch",
        label: "Switch to this window",
        icon: "arrow-right",
        choice: primaryOf(item),
        primary: true,
      },
    ];
  }
  const { app } = item;
  const running = app.windows.length > 0;
  const actions: Action[] = [];
  if (running) {
    actions.push({
      id: "new",
      label: "New window",
      icon: "monitor",
      choice: { kind: "newWindow", id: app.id },
      primary: false,
    });
  } else {
    actions.push({
      id: "open",
      label: "Open",
      icon: "arrow-right",
      choice: primaryOf(item),
      primary: true,
    });
  }
  if (!app.packaged) {
    actions.push({
      id: "admin",
      label: "Run as administrator",
      icon: "shield-check",
      choice: { kind: "elevated", id: app.id },
      primary: false,
    });
  }
  if (app.located) {
    actions.push({
      id: "location",
      label: "Open file location",
      icon: "folder-open",
      choice: { kind: "location", id: app.id },
      primary: false,
    });
  }
  return actions;
}

/** The line under the results: what the keys do for this row. */
export function hintOf(item: Item | undefined): string {
  if (!item) return "Up and Down move. Enter opens.";
  if (item.kind === "calc") return "Enter copies the result.";
  if (item.kind === "window") return "Enter switches to this window.";
  if (item.app.windows.length > 0)
    return "Enter switches to the last window you used.";
  return "Enter opens. Up and Down move. Tab moves to the actions.";
}

/** The row the arrow keys land on from `at`, `step` rows on, kept in the list. */
export function moved(at: number, step: number, count: number): number {
  if (count === 0) return -1;
  if (at < 0) return step > 0 ? 0 : count - 1;
  return Math.min(count - 1, Math.max(0, at + step));
}
