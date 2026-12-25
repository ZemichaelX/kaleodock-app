import { describe, expect, it, vi } from "vitest";
import type { SearchApp, SearchResults } from "../ipc/core";
import {
  actionsOf,
  hintOf,
  itemsOf,
  labelOf,
  menuOf,
  moved,
  primaryOf,
  viewOf,
} from "./results";
import type { Found } from "./results";
import { ALL_COMMANDS, findCommands } from "../widgets/local/commands";
import type { CommandState } from "../widgets/local/commands";

const app = (name: string, extra: Partial<SearchApp> = {}): SearchApp => ({
  id: `start:${name}`,
  name,
  icon: `start:${name}`,
  windows: [],
  packaged: false,
  located: false,
  pinned: false,
  ...extra,
});

const results = (extra: Partial<SearchResults>): SearchResults => ({
  query: "x",
  calc: null,
  apps: [],
  windows: [],
  ready: true,
  room: 0,
  ...extra,
});

describe("search results", () => {
  it("puts a calculation first, then the best app, then the other apps and windows", () => {
    const view = viewOf(
      results({
        calc: { expression: "1 + 1", result: "2", copy: "2" },
        apps: [app("Paint")],
        windows: [
          {
            window: { id: "1", title: "Plan", minimized: false },
            app: "Word",
            icon: "path:word",
          },
        ],
      }),
      false,
    );
    expect(
      view.kind === "results" && view.groups.map((group) => group.label),
    ).toEqual(["Best match", "Apps", "Windows"]);
    expect(itemsOf(view).map((item) => item.kind)).toEqual([
      "calc",
      "app",
      "window",
    ]);
  });

  it("has no results when nothing matches, and the pinned apps with no query", () => {
    expect(viewOf(results({ query: " qwzx " }), false)).toEqual({
      kind: "none",
      query: "qwzx",
    });
    expect(
      viewOf(results({ query: "", apps: [app("Paint")] }), false).kind,
    ).toBe("pinned");
    expect(
      viewOf(results({ query: "", apps: [app("Paint")] }), true).kind,
    ).toBe("results");
  });

  it("offers Run as administrator only for programs, and the file location only where known", () => {
    const ids = (one: SearchApp) =>
      actionsOf({ kind: "app", id: "a", app: one }).map((action) => action.id);
    expect(ids(app("Paint", { located: true }))).toEqual([
      "open",
      "admin",
      "location",
    ]);
    expect(ids(app("Photos", { packaged: true }))).toEqual(["open"]);
    const running = app("Word", {
      windows: [{ id: "1", title: "Plan", minimized: false }],
    });
    expect(ids(running)).toEqual(["new", "admin"]);
    expect(hintOf({ kind: "app", id: "a", app: running })).toBe(
      "Enter switches to the last window you used.",
    );
    expect(labelOf({ kind: "app", id: "a", app: running })).toBe(
      "Word, App, 1 window",
    );
  });

  it("keeps the selection in the list", () => {
    expect(moved(-1, 1, 3)).toBe(0);
    expect(moved(-1, -1, 3)).toBe(2);
    expect(moved(1, 6, 3)).toBe(2);
    expect(moved(1, -6, 3)).toBe(0);
    expect(moved(0, 1, 0)).toBe(-1);
  });
});

describe("Kaleo's commands", () => {
  const still: CommandState = { on: false, asks: false, said: null };
  const found = (query: string, state = still): Found[] =>
    findCommands(query).map((command) => ({ command, state }));
  const titles = (query: string, apps: SearchApp[]) =>
    itemsOf(viewOf(results({ query, apps }), false, found(query))).map(labelOf);

  it("finds a command by the start of a word, its other words too", () => {
    const names = (query: string) =>
      findCommands(query).map(({ name }) => name);
    expect(names("mute")).toEqual(["Mute mic", "Mute sound"]);
    expect(names("so")).toEqual(["Mute sound"]);
    expect(names("recycle bin")).toEqual(["Empty bin"]);
    expect(names("clipboard")).toEqual(["Clear copied"]);
    expect(names("ute")).toEqual([]);
    expect(names("  ")).toEqual([]);
    // Every one of the widget's can be found by its name.
    for (const { name } of ALL_COMMANDS) expect(names(name)[0]).toBe(name);
  });

  it("puts one first only when its name starts with the query and the app's doesn't", () => {
    expect(titles("lock", [app("Clock")])).toEqual([
      "Lock PC, Command",
      "Clock, App",
    ]);
    expect(titles("mu", [app("Music")])).toEqual([
      "Music, App",
      "Mute mic, Command",
      "Mute sound, Command",
      "Play or pause, Command",
    ]);
    expect(titles("sleep", [])).toEqual(["Sleep, Command"]);
  });

  // KD-174: small letters are others in Turkish, where I becomes ı.
  it("puts Instagram first for inst on a Turkish PC", () => {
    const small = vi
      .spyOn(String.prototype, "toLocaleLowerCase")
      .mockImplementation(function (this: string) {
        return this.replaceAll("I", "ı").replaceAll("İ", "i").toLowerCase();
      });
    expect(titles("mu", [app("MÜZİK")])[0]).toBe("MÜZİK, App");
    expect(titles("lock", [app("Clock")])[0]).toBe("Lock PC, Command");
    small.mockRestore();
  });

  // KD-252: "Enter does it. The whole PC."
  it("says what Enter does for a command in one sentence", () => {
    const [sound] = found("mute sound", still);
    if (!sound) throw new Error("no command");
    expect(hintOf({ kind: "command", id: "x", found: sound })).toBe("Enter mutes the whole PC.");
    for (const command of ALL_COMMANDS) {
      const hint = hintOf({ kind: "command", id: "x", found: { command, state: still } });
      expect(hint, command.key).toMatch(/^Enter [a-z][^.!]*\.$/);
      expect(hint, command.key).not.toContain("does it");
    }
  });

  it("says how it stands and what Enter does", () => {
    const [mic] = found("mute mic", { ...still, on: true });
    const [bin] = found("empty bin", { ...still, asks: true });
    if (!mic || !bin) throw new Error("no commands");
    const row = (one: Found) => ({
      kind: "command" as const,
      id: "x",
      found: one,
    });
    expect(labelOf(row(mic))).toBe("Mute mic, Command, on");
    expect(hintOf(row(mic))).toBe("Enter unmutes it.");
    expect(actionsOf(row(mic))[0]?.label).toBe("Unmute mic");
    expect(labelOf(row(bin))).toBe("Empty bin, Enter again to do it");
    expect(actionsOf(row(bin))[0]?.label).toBe("Empty it for good");
    expect(primaryOf(row(bin))).toEqual({ kind: "command", key: "bin" });
  });
});

describe("an app's menu in Start search", () => {
  const item = (found: SearchApp) => ({ kind: "app" as const, id: found.id, app: found });

  it("pins and unpins in the words of the app's menu in the dock", () => {
    expect(menuOf(item(app("Notepad")))).toMatchObject({
      label: "Pin to dock",
      icon: "pin",
      choice: { kind: "pin", id: "start:Notepad" },
    });
    expect(menuOf(item(app("Notepad", { id: "dock:path:n", pinned: true })))).toMatchObject({
      label: "Unpin from dock",
      icon: "pin-off",
      choice: { kind: "unpin", id: "dock:path:n" },
    });
  });

  it("is for apps only", () => {
    expect(menuOf(undefined)).toBeNull();
    expect(
      menuOf({ kind: "calc", id: "calc", calc: { expression: "1 + 1", result: "2", copy: "2" } }),
    ).toBeNull();
  });
});
