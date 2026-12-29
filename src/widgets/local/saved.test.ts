import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { entry, fresh } from "../focus";
import { matchSaved, put, sendSaved } from "./saved";
import type { SavedCore, SavedEntry } from "./saved";
import { load, prune, save } from "./store";
import { noteStore } from "./notes";

const NOTES = "kd.notes.0";

function fakeCore(kept: SavedEntry[] = []) {
  return {
    saveWidget: vi.fn<SavedCore["saveWidget"]>(() => Promise.resolve()),
    savedWidgets: vi.fn(() => Promise.resolve(kept)),
  };
}

const note = (text: string) => [{ id: 1, text, items: [], edited: 1 }];

describe("what widgets keep, and the core's copy", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });
  afterEach(() => {
    sendSaved(null);
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("goes to the core too, each time later than the last, also with the clock set back", () => {
    const core = fakeCore();
    sendSaved(core);
    vi.useFakeTimers({ now: 5000 });
    save(noteStore, 0, note("milk"));
    vi.setSystemTime(1000);
    save(noteStore, 0, note("milk and bread"));
    expect(core.saveWidget.mock.calls.map(([key, , at]) => [key, at])).toEqual([
      [NOTES, 5000],
      [NOTES, 5001],
    ]);
    expect(core.saveWidget.mock.lastCall?.[1]).toContain("milk and bread");
    expect(load(noteStore, 0)[0]?.text).toBe("milk and bread");
  });

  it("goes to the core when the page's storage takes nothing", () => {
    const core = fakeCore();
    sendSaved(core);
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    save(noteStore, 0, note("milk"));
    expect(core.saveWidget).toHaveBeenCalledOnce();
  });

  it("brings back at the start what the page's storage lost, and every page hears it", async () => {
    // The disk was full: the page's storage has the note as it was before.
    vi.useFakeTimers({ now: 10 });
    save(noteStore, 0, note("old"));
    vi.useRealTimers();
    const heard: (string | null)[] = [];
    const hear = (event: StorageEvent) => heard.push(event.key);
    window.addEventListener("storage", hear);
    const focus = { ...fresh(Date.now()), round: 3 };
    const core = fakeCore([
      { key: NOTES, value: JSON.stringify(note("new")), at: 20 },
      { key: "kaleo.focus.4", value: JSON.stringify(focus), at: 20 },
    ]);
    await matchSaved(core);
    window.removeEventListener("storage", hear);
    expect(load(noteStore, 0)[0]?.text).toBe("new");
    expect(entry(4, 0)?.focus.round).toBe(3);
    expect(heard).toEqual([NOTES, "kaleo.focus.4"]);
    // It came from the core: nothing to send back.
    expect(core.saveWidget).not.toHaveBeenCalled();
  });

  it("gives the core what it doesn't have: a version before the copies, or a write that failed", async () => {
    window.localStorage.setItem("kd.todos.0", "[]");
    vi.useFakeTimers({ now: 30 });
    save(noteStore, 0, note("new"));
    vi.useRealTimers();
    // Kaleo's own log of the day has no copy.
    window.localStorage.setItem("kd.use.0", "[]");
    window.localStorage.setItem("other", "x");
    const core = fakeCore([{ key: NOTES, value: JSON.stringify(note("old")), at: 20 }]);
    await matchSaved(core);
    expect(load(noteStore, 0)[0]?.text).toBe("new");
    expect(core.saveWidget.mock.calls.map(([key, , at]) => [key, at]).sort()).toEqual([
      [NOTES, 30],
      ["kd.todos.0", 1],
    ]);
  });

  it("a removed widget's goes from both, and leaves nothing behind", () => {
    const core = fakeCore();
    sendSaved(core);
    put("kd.sticky.2", "{}");
    put("kd.sticky.3", "{}");
    prune("kd.sticky", [3]);
    expect(core.saveWidget.mock.lastCall?.slice(0, 2)).toEqual(["kd.sticky.2", null]);
    expect(Object.keys(window.localStorage).sort()).toEqual(["kaleo.at.kd.sticky.3", "kd.sticky.3"]);
  });

  it("without a core, as in the library's previews, nothing is copied", () => {
    expect(put("kd.sticky.2", "{}")).toBe(true);
  });
});
