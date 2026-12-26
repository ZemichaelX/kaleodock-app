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
import { fold } from "../language/fold";
import type { Command, CommandKey, CommandState } from "../widgets/local/commands";

/** One of Kaleo's commands (the Commands widget's list) and how it stands. */
export interface Found {
  command: Command;
  state: CommandState;
}

/** One row of the results: an app, a window, a command or a calculation. */
export type Item =
  | { kind: "calc"; id: string; calc: SearchCalc }
  | { kind: "app"; id: string; app: SearchApp }
  | { kind: "window"; id: string; hit: SearchWindowHit }
  | { kind: "command"; id: string; found: Found };

/** What Enter on a row, or an action beside it, does. */
export type Choice = SearchChoice | { kind: "command"; key: CommandKey };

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

const commandItem = (found: Found): Item => ({
  kind: "command",
  id: `command:${found.command.key}`,
  found,
});
/** What undoes a command that is on, for its button and the line below. */
function undoOf({ key, name }: Command): { label: string; hint: string } {
  if (key === "mic" || key === "sound")
    return { label: `Un${name.toLowerCase()}`, hint: "Enter unmutes it." };
  if (key === "focus") return { label: "End focus", hint: "Enter ends it." };
  return { label: "Turn off", hint: "Enter turns it off." };
}

/**
 * What Enter does for a command that is off, as one sentence (KD-252: it
 * was "Enter does it." with the command's small text hung on, which read
 * "Enter does it. The whole PC.").
 */
const DOES: Record<CommandKey, string> = {
  bin: "Enter empties the bin.",
  lock: "Enter locks the PC.",
  dark: "Enter turns dark mode on, for Windows and apps.",
  explorer: "Enter opens a File Explorer window.",
  forget: "Enter empties the clipboard.",
  mic: "Enter mutes the mic for every app.",
  sleep: "Enter puts the PC to sleep.",
  focus: "Enter starts 25 minutes without notifications.",
  sound: "Enter mutes the whole PC.",
  quiet: "Enter turns Do not disturb on.",
  play: "Enter plays or pauses what plays now.",
  downloads: "Enter opens the Downloads folder.",
};

/** Commands a query shows at most. */
export const MAX_COMMANDS = 4;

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
 * best app, then a command, then the best window), then the other apps,
 * the commands and the windows found by their title; "No results" when
 * nothing is found. A command whose name starts with the query goes
 * before an app whose name doesn't ("lock" is Lock PC, not Clock).
 */
export function viewOf(
  results: SearchResults,
  all: boolean,
  found: readonly Found[] = [],
): View {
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
  const commands = found.slice(0, MAX_COMMANDS).map(commandItem);
  const asked = fold(results.query.trim());
  const starts = (name: string | undefined) =>
    name !== undefined && fold(name).startsWith(asked);
  const named =
    starts(found[0]?.command.name) && !starts(results.apps[0]?.name);
  const best =
    calc[0] ??
    (named ? commands.shift() : undefined) ??
    apps.shift() ??
    commands.shift() ??
    windows.shift();
  if (!best) return { kind: "none", query: results.query.trim() };
  const groups: Group[] = [{ label: "Best match", items: [best] }];
  if (apps.length > 0) groups.push({ label: "Apps", items: apps });
  if (commands.length > 0)
    groups.push({ label: "Commands", items: commands });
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
    case "command": {
      const { command, state } = item.found;
      return {
        title: command.name,
        detail: state.asks
          ? "Enter again to do it"
          : (state.said ?? (state.on ? "Command, on" : "Command")),
      };
    }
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
export function primaryOf(item: Item): Choice {
  switch (item.kind) {
    case "calc":
      return { kind: "copy", text: item.calc.copy };
    case "app":
      return { kind: "open", id: item.app.id };
    case "window":
      return { kind: "window", id: item.hit.window.id };
    case "command":
      return { kind: "command", key: item.found.command.key };
  }
}

/** An action in the details (Figma 689:65104): what it says and does. */
export interface Action {
  id: string;
  label: string;
  icon: IconName;
  choice: Choice;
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
  if (item.kind === "command") {
    const { command, state } = item.found;
    return [
      {
        id: "command",
        label: state.asks
          ? "Empty it for good"
          : state.on
            ? undoOf(command).label
            : command.name,
        icon: command.icon,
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

/**
 * What the row's menu offers (a right-click, or the menu key): for an app,
 * "Pin to dock" or "Unpin from dock", in the words of the app's menu in
 * the dock. Nothing else has a menu.
 */
export function menuOf(item: Item | undefined): Action | null {
  if (item?.kind !== "app") return null;
  const { id, pinned } = item.app;
  return pinned
    ? {
        id: "unpin",
        label: "Unpin from dock",
        icon: "pin-off",
        choice: { kind: "unpin", id },
        primary: false,
      }
    : {
        id: "pin",
        label: "Pin to dock",
        icon: "pin",
        choice: { kind: "pin", id },
        primary: false,
      };
}

/** The line under the results: what the keys do for this row. */
export function hintOf(item: Item | undefined): string {
  if (!item) return "Up and Down move. Enter opens.";
  if (item.kind === "calc") return "Enter copies the result.";
  if (item.kind === "window") return "Enter switches to this window.";
  if (item.kind === "command") {
    const { command, state } = item.found;
    if (state.asks) return "This can’t be undone. Enter empties the bin.";
    return state.on ? undoOf(command).hint : DOES[command.key];
  }
  // By name: "the last window you used" read as any app's, not the marked
  // one's (KD-455).
  if (item.app.windows.length > 0)
    return `Enter switches to ${linesOf(item).title}.`;
  return "Enter opens. Up and Down move. Tab moves to the actions.";
}

/** The row the arrow keys land on from `at`, `step` rows on, kept in the list. */
export function moved(at: number, step: number, count: number): number {
  if (count === 0) return -1;
  if (at < 0) return step > 0 ? 0 : count - 1;
  return Math.min(count - 1, Math.max(0, at + step));
}
