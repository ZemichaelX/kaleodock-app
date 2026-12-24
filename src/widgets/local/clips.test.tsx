import { readFileSync } from "node:fs";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { clipOf, countText } from "./clips";
import { ClipsWidget } from "./ClipsWidget";
import type { Clip, Clips, ClipsCore, LocalCore } from "./core";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const NOW = new Date(2026, 11, 22, 15, 30).getTime();
const clip = (id: number, text: string, more: Partial<Clip> = {}): Clip => ({ id, text, cut: false, at: NOW - id * 60_000, pinned: false, ...more });

const settle = (ms = 5) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

/** A core that keeps clips as the real one does. */
function clipsCore(first: readonly Clip[], more: Partial<Clips> = {}) {
  let state: Clips = { paused: false, kept: first.length, full: false, clips: first, ...more };
  let hear: (() => void) | undefined;
  const change = (next: Partial<Clips>) => {
    state = { ...state, ...next };
    state.kept = state.clips.length;
    hear?.();
  };
  const core = {
    read: vi.fn((search: string) => Promise.resolve({ ...state, clips: state.clips.filter(({ text }) => text.toLowerCase().includes(search.toLowerCase())) })),
    listen: vi.fn((listener: () => void) => {
      hear = listener;
      return Promise.resolve(() => {
        hear = undefined;
      });
    }),
    copy: vi.fn((id: number) => Promise.resolve(id !== 99)),
    pin: vi.fn((id: number, pinned: boolean) => {
      change({ clips: state.clips.map((one) => (one.id === id ? { ...one, pinned } : one)) });
    }),
    pause: vi.fn((paused: boolean) => {
      change({ paused });
    }),
    clear: vi.fn(() => {
      change({ clips: [] });
    }),
  } satisfies ClipsCore;
  return { core, change };
}

const show = (size: "S" | "M" | "L", core: ClipsCore) => {
  const takeKeyboard = vi.fn();
  render(<ClipsWidget size={size} calendar={calendar} core={{ clips: core, takeKeyboard }} />);
  return takeKeyboard;
};
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole("button", { name }));
};
const rows = () => screen.queryAllByRole("listitem").map((row) => row.textContent);

const three = [clip(1, "https://www.example.com/tide/"), clip(2, "Tide tables\r\n  for the week"), clip(3, "#C9A46A", { pinned: true })];

describe("what a clip is", () => {
  it("tells links and colours from other text", () => {
    expect(clipOf("https://www.example.com/tide/")).toEqual({ icon: "link", words: "example.com/tide" });
    expect(clipOf(" #c9a46a ")).toEqual({ colour: "#c9a46a", words: "#c9a46a" });
    expect(clipOf("one\r\n\ttwo   three")).toEqual({ icon: "clipboard-list", words: "one two three" });
    // A link within a sentence, a javascript address and an issue number are text.
    for (const text of ["see https://example.com", "javascript:alert(1)", "#1234", "www."]) expect(clipOf(text)).toMatchObject({ icon: "clipboard-list" });
    expect([countText(1, "en-GB"), countText(12, "en-GB"), countText(1000, "en-GB")]).toEqual(["1 clip", "12 clips", "1,000 clips"]);
  });
});

describe("Clipboard history", () => {
  it("shows the last three at M, and a press copies one again", async () => {
    const { core, change } = clipsCore([...three, clip(4, "older")]);
    show("M", core);
    await settle();
    expect(rows()).toEqual(["example.com/tide1 min ago", "Tide tables for the week2 min ago", "#C9A46A3 min ago"]);
    press(/^Copy Tide tables/);
    await settle();
    expect(core.copy).toHaveBeenCalledWith(2);
    expect(screen.getByRole("button", { name: "Copy Tide tables for the week, Copied" })).toBeTruthy();
    // Something new was copied in another app.
    act(() => {
      change({ clips: [clip(0, "new"), ...three] });
    });
    await settle();
    expect(rows()[0]).toBe("newJust now");
    await settle(2100);
    expect(screen.queryByText("Copied")).toBeNull();
  });

  it("doesn't say Copied when Windows refused", async () => {
    const { core } = clipsCore([clip(99, "busy")]);
    show("S", core);
    await settle();
    press("Copy it again");
    await settle();
    expect(core.copy).toHaveBeenCalledWith(99);
    expect(screen.queryByRole("button", { name: "Copied" })).toBeNull();
  });

  it("pauses and resumes at every size", async () => {
    for (const size of ["S", "M", "L"] as const) {
      const { core } = clipsCore(three);
      show(size, core);
      await settle();
      press("Pause");
      await settle();
      expect(core.pause).toHaveBeenLastCalledWith(true);
      expect(document.body.textContent).toMatch(/paused/i);
      press("Resume");
      await settle();
      expect(core.pause).toHaveBeenLastCalledWith(false);
      document.body.replaceChildren();
    }
  });

  it("clears only on a second press", async () => {
    const { core } = clipsCore(three);
    show("M", core);
    await settle();
    press("Clear");
    expect(core.clear).not.toHaveBeenCalled();
    await settle(4100);
    press("Clear");
    press(/Press again/);
    await settle();
    expect(core.clear).toHaveBeenCalledOnce();
    expect(rows()).toEqual([]);
    expect(screen.getByText(/It is never saved/)).toBeTruthy();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Clear" }).disabled).toBe(true);
  });

  it("searches in the core and shows the pinned ones", async () => {
    const { core } = clipsCore(three);
    const takeKeyboard = show("L", core);
    await settle();
    const field = screen.getByRole("textbox");
    fireEvent.focus(field);
    expect(takeKeyboard).toHaveBeenCalled();
    fireEvent.change(field, { target: { value: "tide" } });
    await settle();
    expect(core.read).toHaveBeenLastCalledWith("tide");
    expect(rows()).toHaveLength(2);
    expect(screen.getByText("3 clips")).toBeTruthy();
    fireEvent.change(field, { target: { value: "nothing like it" } });
    await settle();
    expect(screen.getByText("No clip has those words.")).toBeTruthy();
    fireEvent.keyDown(field, { key: "Escape" });
    await settle();
    press("Pinned");
    expect(rows()).toHaveLength(1);
    press("Pin #C9A46A");
    await settle();
    expect(core.pin).toHaveBeenCalledWith(3, false);
    expect(rows()).toEqual([]);
  });

  it("pins no more when ten are pinned", async () => {
    const { core } = clipsCore(three, { full: true });
    show("M", core);
    await settle();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Pin example.com/tide" }).disabled).toBe(true);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Pin #C9A46A" }).disabled).toBe(false);
  });

  it("keeps nothing in the page's own storage", async () => {
    const save = vi.spyOn(Storage.prototype, "setItem");
    const { core } = clipsCore(three);
    show("L", core);
    await settle();
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "tide" } });
    await settle();
    press("Pause");
    press(/^Copy Tide tables/);
    await settle(5000);
    expect(save).not.toHaveBeenCalled();
    expect(window.localStorage.length + window.sessionStorage.length).toBe(0);
    save.mockRestore();
  });

  it("has a tile that says the last one and pauses", async () => {
    const { core } = clipsCore(three);
    render(
      <LocalTile
        kind="clipboardHistory"
        id={1}
        calendar={calendar}
        core={{ clips: core } as unknown as LocalCore}
        frame={({ label, onPress, children }) => (
          <button type="button" aria-label={label} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );
    await settle();
    press("Clipboard history, last copied: example.com/tide. Press to pause");
    await settle();
    expect(core.pause).toHaveBeenCalledWith(true);
    // While it is paused nothing copied is shown in the dock.
    expect(screen.getByRole("button", { name: "Clipboard history is paused. Press to resume" }).textContent).toBe("Paused");
  });
});

describe("the check on Windows (scripts/ci/clipboard.ps1)", () => {
  it("looks for the buttons and words the widget has", async () => {
    const script = readFileSync("scripts/ci/clipboard.ps1", "utf8");
    const marker = "kaleo-marker-0123456789abcdef0123456789abcdef";
    // In the order it presses them, each in the state the press before left.
    const presses = [...script.matchAll(/Invoke-WidgetButton (['"])(.+?)\1/g)].map(([, , pattern = ""]) => new RegExp(pattern.replace("$marker", marker), "i"));
    expect(presses).toHaveLength(5);
    const { core } = clipsCore([clip(1, `${marker} resumed`), clip(2, `${marker} one`)]);
    show("L", core);
    await settle();
    const search = /Wait-Shown '(Search .+?)'/.exec(script)?.[1] ?? "missing";
    expect(screen.getByRole("textbox", { name: search })).toBeTruthy();
    for (const pattern of presses) {
      press(pattern);
      await settle();
      if (pattern.source === "^Pause$") expect(document.body.textContent).toContain("Paused");
    }
    expect(core.pause.mock.calls).toEqual([[true], [false]]);
    expect(core.copy.mock.calls).toEqual([[2]]);
    expect(core.clear).toHaveBeenCalledOnce();
  });
});
