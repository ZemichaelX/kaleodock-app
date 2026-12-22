import { describe, expect, it } from "vitest";
import type { SearchApp, SearchResults } from "../ipc/core";
import { actionsOf, hintOf, itemsOf, labelOf, moved, viewOf } from "./results";

const app = (name: string, extra: Partial<SearchApp> = {}): SearchApp => ({
  id: `start:${name}`,
  name,
  icon: `start:${name}`,
  windows: [],
  packaged: false,
  located: false,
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
