import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FrostView, GlassView } from "../ipc/bindings";
import { dockFilled, dockPlaced, dockWaits, followGlass, STARTS_MS, WAITS_MS } from "./follow";

const clear: GlassView = { style: "clear", asked: false, guardDock: 0, frost: 0 };
const picture: FrostView = {
  url: "data:image/bmp;base64,Qk0=",
  left: -0,
  top: -40,
  width: 1920,
  height: 1080,
  tint: [10, 20, 30],
};

function fake(now = clear, frost: FrostView | null = picture) {
  const heard: { tell: (glass: GlassView) => void } = { tell: () => undefined };
  const source = {
    readGlass: vi.fn(() => Promise.resolve(now)),
    onGlass: vi.fn((listener: (glass: GlassView) => void) => {
      heard.tell = listener;
      return Promise.resolve(() => undefined);
    }),
    readFrost: vi.fn(() => Promise.resolve(frost)),
  };
  return { source, heard };
}

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement("div");
  dockPlaced(root);
});
afterEach(() => {
  vi.useRealTimers();
});
const frostOf = (name: string) => root.style.getPropertyValue(`--kd-frost-${name}`);

describe("the glass on a page's root", () => {
  it("leaves Clear and Auto as the page is", async () => {
    const { source } = fake();
    await followGlass(source, { over: "dock" }, root);
    expect(root.getAttributeNames()).toEqual([]);
    expect(source.readFrost).not.toHaveBeenCalled();
  });

  it("says the style, that the tone was asked for and the guard, and takes them back", async () => {
    const { source, heard } = fake({ style: "prism", asked: true, guardDock: 30, helpDock: 41, frost: 0 });
    await followGlass(source, { over: "dock" }, root);
    expect(root.dataset).toMatchObject({ glass: "prism", asked: "", guarded: "", help: "" });
    expect(root.style.getPropertyValue("--kd-guard")).toBe("30%");
    expect(root.style.getPropertyValue("--kd-help")).toBe("41%");
    heard.tell(clear);
    expect(root.getAttributeNames().filter((name) => name.startsWith("data-"))).toEqual([]);
    expect(root.style.getPropertyValue("--kd-guard")).toBe("");
    expect(root.style.getPropertyValue("--kd-help")).toBe("");
  });

  it("shows the dock once its look is known, with that look, and never hides it again (KD-525)", async () => {
    const { source, heard } = fake({ ...clear, dockTone: "dark", guardDock: 30, dockWaits: true });
    await followGlass(source, { over: "dock" }, root);
    expect(dockWaits(root)).toBe(true);
    heard.tell({ ...clear, dockTone: "light", guardDock: 72, dockWaits: false });
    expect(dockWaits(root)).toBe(false);
    expect(root.dataset).toMatchObject({ tone: "light", guarded: "" });
    heard.tell({ ...clear, dockWaits: true });
    expect(dockWaits(root)).toBe(false);
  });

  it("shows the dock only once its place is known as well, or after the same second (KD-560)", async () => {
    vi.useFakeTimers();
    const fresh = document.createElement("div");
    const { source, heard } = fake({ ...clear, dockWaits: true });
    await followGlass(source, { over: "dock" }, fresh);
    heard.tell({ ...clear, dockTone: "light", dockWaits: false });
    expect(dockWaits(fresh)).toBe(true);
    dockPlaced(fresh);
    expect(dockWaits(fresh)).toBe(false);

    // The place first, then the look.
    const other = document.createElement("div");
    await followGlass(source, { over: "dock" }, other);
    dockPlaced(other);
    expect(dockWaits(other)).toBe(true);
    heard.tell({ ...clear, dockTone: "light", dockWaits: false });
    expect(dockWaits(other)).toBe(false);

    // The place never comes.
    const lost = document.createElement("div");
    await followGlass(fake().source, { over: "dock" }, lost);
    vi.advanceTimersByTime(WAITS_MS - 1);
    expect(dockWaits(lost)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(dockWaits(lost)).toBe(false);
  });

  it("shows the dock after a second at the latest, whatever the core says", async () => {
    vi.useFakeTimers();
    const { source, heard } = fake({ ...clear, dockWaits: true });
    await followGlass(source, { over: "dock" }, root);
    vi.advanceTimersByTime(WAITS_MS - 1);
    heard.tell({ ...clear, dockWaits: true });
    expect(dockWaits(root)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(dockWaits(root)).toBe(false);
  });

  it("waits longer for its look and its place as Kaleo starts, and not for good (KD-561, KD-572)", async () => {
    vi.useFakeTimers();
    // On a slow PC the look came just after the second.
    const { source, heard } = fake({ ...clear, dockTone: "dark", dockWaits: true, overTaskbar: true });
    await followGlass(source, { over: "dock" }, root);
    dockPlaced(root);
    vi.advanceTimersByTime(WAITS_MS + 100);
    expect(dockWaits(root)).toBe(true);
    heard.tell({ ...clear, dockTone: "light", guardDock: 70, overTaskbar: true });
    expect(dockWaits(root)).toBe(false);
    expect(root.dataset.tone).toBe("light");

    // Its place as well.
    const lost = document.createElement("div");
    const { source: known } = fake({ ...clear, overTaskbar: true });
    await followGlass(known, { over: "dock" }, lost);
    vi.advanceTimersByTime(WAITS_MS + 100);
    expect(dockWaits(lost)).toBe(true);
    dockPlaced(lost);
    expect(dockWaits(lost)).toBe(false);

    const slow = document.createElement("div");
    dockPlaced(slow);
    const { source: never } = fake({ ...clear, dockWaits: true, overTaskbar: true });
    await followGlass(never, { over: "dock" }, slow);
    vi.advanceTimersByTime(STARTS_MS - 1);
    expect(dockWaits(slow)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(dockWaits(slow)).toBe(false);

    // With no taskbar under it, the second counts.
    const again = document.createElement("div");
    dockPlaced(again);
    const { source: later } = fake({ ...clear, dockWaits: true, overTaskbar: false });
    await followGlass(later, { over: "dock" }, again);
    vi.advanceTimersByTime(WAITS_MS);
    expect(dockWaits(again)).toBe(false);
  });

  it("comes with its apps' icons, and with those it has after a second (KD-550)", async () => {
    vi.useFakeTimers();
    dockPlaced(root);
    // Read by the core, but not there yet; then there, but one too few.
    const { source, heard } = fake({ ...clear, dockIcons: -1 });
    await followGlass(source, { over: "dock" }, root);
    vi.advanceTimersByTime(700);
    expect(dockWaits(root)).toBe(true);
    heard.tell({ ...clear, dockIcons: 3 });
    dockFilled(2, root);
    expect(dockWaits(root)).toBe(true);
    dockFilled(3, root);
    expect(dockWaits(root)).toBe(false);

    // No longer than that.
    const slow = document.createElement("div");
    dockPlaced(slow);
    const { source: never } = fake({ ...clear, dockIcons: -1, overTaskbar: true });
    await followGlass(never, { over: "dock" }, slow);
    vi.advanceTimersByTime(WAITS_MS - 1);
    expect(dockWaits(slow)).toBe(true);
    vi.advanceTimersByTime(1);
    expect(dockWaits(slow)).toBe(false);
  });

  it("has no other page wait for the dock's look", async () => {
    const { source } = fake({ ...clear, dockWaits: true });
    await followGlass(source, { over: "widgets" }, root);
    expect(dockWaits(root)).toBe(false);
  });

  it("gives the dock its own tone, whatever colour scheme the pages share (KD-478)", async () => {
    const { source, heard } = fake({ ...clear, dockTone: "dark", guardDock: 67 });
    await followGlass(source, { over: "dock" }, root);
    expect(root.dataset).toMatchObject({ tone: "dark", guarded: "" });
    heard.tell({ ...clear, dockTone: "light", guardDock: 72 });
    expect(root.dataset.tone).toBe("light");
    // Not looked at yet: it follows the desk's.
    heard.tell({ ...clear, dockTone: "auto" });
    expect(root.dataset).not.toHaveProperty("tone");
  });

  it("keeps the dock's tone off every other page", async () => {
    for (const over of ["widgets", "desk", null] as const) {
      const { source } = fake({ ...clear, dockTone: "dark" });
      await followGlass(source, { over }, root);
      expect(root.dataset).not.toHaveProperty("tone");
    }
  });

  it("guards the dock, and leaves the widgets and what moves over the desk to theirs", async () => {
    const { source } = fake({ ...clear, asked: true, guardDock: 62 });
    await followGlass(source, { over: "widgets" }, root);
    expect(root.dataset).not.toHaveProperty("guard");
    expect(root.dataset).not.toHaveProperty("guarded");
    await followGlass(source, { over: "dock" }, root);
    expect(root.dataset).toHaveProperty("guarded");
    delete root.dataset.guarded;
    await followGlass(source, { over: "desk" }, root);
    expect(root.dataset).not.toHaveProperty("guard");
    expect(root.dataset).not.toHaveProperty("guarded");
  });

  it("keeps the dock's guard and the desk's picture off a popup, which has its own look", async () => {
    const { source } = fake({ style: "frost", asked: true, guardDock: 62, frost: 1 });
    await followGlass(source, { over: null }, root);
    expect(root.dataset).toMatchObject({ glass: "frost", asked: "" });
    expect(root.dataset).not.toHaveProperty("guard");
    expect(root.dataset).not.toHaveProperty("guarded");
    expect(source.readFrost).not.toHaveBeenCalled();
  });

  it("places Frost's picture, once for each new one, and drops it with the style", async () => {
    const { source, heard } = fake({ ...clear, style: "frost", frost: 1 });
    await followGlass(source, { over: "dock" }, root);
    await vi.waitFor(() => {
      expect(frostOf("url")).toContain("data:image/bmp");
    });
    expect(frostOf("top")).toBe("-40px");
    expect(frostOf("size")).toBe("1920px 1080px");
    expect(frostOf("tint")).toBe("rgb(10 20 30)");
    heard.tell({ ...clear, style: "frost", frost: 1, guardDock: 62 });
    expect(source.readFrost).toHaveBeenCalledTimes(1);
    heard.tell({ ...clear, style: "frost", frost: 2 });
    expect(source.readFrost).toHaveBeenCalledTimes(2);
    heard.tell(clear);
    await vi.waitFor(() => {
      expect(frostOf("url")).toBe("");
    });
    expect(frostOf("tint")).toBe("");
  });

  it("lets a change heard before the answer win", async () => {
    const { source, heard } = fake();
    source.readGlass.mockImplementation(() => {
      heard.tell({ ...clear, style: "solid" });
      return Promise.resolve(clear);
    });
    await followGlass(source, { over: "dock" }, root);
    expect(root.dataset.glass).toBe("solid");
  });

  it("shows no picture where it can't be read", async () => {
    const { source } = fake({ ...clear, style: "frost", frost: 1 });
    source.readFrost.mockRejectedValue(new Error("no"));
    await followGlass(source, { over: "dock" }, root);
    await Promise.resolve();
    expect(frostOf("url")).toBe("");
    expect(root.dataset.glass).toBe("frost");
  });

  it("asks where it is again once the window has been sized", async () => {
    vi.useFakeTimers();
    const { source } = fake({ ...clear, style: "frost", frost: 1 });
    await followGlass(source, { over: "dock" }, root);
    for (let i = 0; i < 5; i += 1) window.dispatchEvent(new Event("resize"));
    vi.advanceTimersByTime(150);
    expect(source.readFrost).toHaveBeenCalledTimes(2);
  });
});
