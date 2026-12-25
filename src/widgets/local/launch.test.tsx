import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { entry, fresh, running, save as saveFocus } from "../focus";
import { CommandsWidget } from "./CommandsWidget";
import type { Found, LocalCore, Quiet, Usage } from "./core";
import { MOST, launchStore, shownApps, turned } from "./launcher";
import type { ListedApp } from "./launcher";
import { LauncherWidget } from "./LauncherWidget";
import { ScreenTimeWidget } from "./ScreenTimeWidget";
import { fewOf, nextEngine, opened, searchStore, sections } from "./search";
import { SearchWidget } from "./SearchWidget";
import { load } from "./store";
import { LocalTile } from "./tiles";
import { appsUsed, columnText, hoursText, todayTimes, weekTimes } from "./usage";
import { forgetIcons } from "./useIcon";
import { HOUR, MINUTE } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Tuesday. */
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();
const NOW = at(22, 15, 30);

/** `minutes` of app `app` from `from` on, in quarters. */
const use = (app: number, from: number, minutes: number): Usage["slots"] =>
  Array.from({ length: Math.ceil(minutes / 15) }, (_, quarter) => ({ at: from + quarter * 15 * MINUTE, app, ms: Math.min(15, minutes - quarter * 15) * MINUTE }));

const usage = (...slots: Usage["slots"][]): Usage => ({ apps: ["Figma", "Chrome", "Spotify"].map((name) => ({ id: name, name })), slots: slots.flat() });
const app = (name: string, pinned = false): ListedApp => ({ id: name, name, pinned });

const found = (kind: Found["kind"], name: string, place: string | null = null): Found => ({ id: `${kind}:${name}`, name, place, kind });

const settle = (ms = 5) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
  forgetIcons();
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("screen time", () => {
  it("adds up today and compares it with the last day used, up to now", () => {
    const times = todayTimes(
      usage(use(0, at(18, 9), 120), use(1, at(18, 14), 180), use(0, at(22, 9), 60), use(1, at(22, 14), 75)),
      NOW,
      "en-GB",
      (ms) => String(new Date(ms).getHours()),
      "long",
    );
    expect(times.total).toBe(135 * MINUTE);
    expect(times.apps.map(({ name }) => name)).toEqual(["Chrome", "Figma"]);
    // Friday had 2 h, and 1 h 30 m from 14:00 to 15:30.
    expect(times.beside).toBe("1h 15m under Friday");
    // At least eight hours, up to the one going on.
    expect(times.bars).toHaveLength(8);
    expect(times).toMatchObject({ first: "8", last: "Now", middle: { words: "12", share: 0.5 } });
  });

  it("says nothing of a day it has nothing to compare with", () => {
    const words = (what: Usage, day: "long" | "short" = "long") => todayTimes(what, NOW, "en-GB", String, day).beside;
    expect(words(usage(use(0, at(22, 9), 60)))).toBeNull();
    expect(words(usage(use(0, at(10, 9), 60), use(0, at(22, 9), 60)))).toBeNull();
    expect(words(usage(use(0, at(21, 9), 60), use(0, at(22, 9), 60)))).toBe("Same as Monday");
    expect(words(usage(use(0, at(21, 9), 60), use(0, at(22, 9), 60)), "short")).toBe("Same as Mon");
  });

  it("compares a week only with a whole one", () => {
    const now = usage(use(0, at(21, 9), 60), use(0, at(22, 9), 60));
    expect(weekTimes(now, NOW, "en-GB", 0)).toMatchObject({ total: 2 * HOUR, beside: null, first: "Mon", last: "Sun" });
    const before = usage(use(0, at(14, 9), 60), use(0, at(17, 9), 60), use(0, at(21, 9), 60), use(0, at(22, 9), 60));
    expect(weekTimes(before, NOW, "en-GB", 0).beside).toBe("1h over last week");
  });

  it("counts an app known by two names once", () => {
    const twice: Usage = { apps: [{ id: "a", name: "Edge" }, { id: "a", name: "Edge" }], slots: [...use(0, at(22, 9), 15), ...use(1, at(22, 10), 15)] };
    expect(appsUsed(twice, 0, NOW)).toEqual([{ id: "a", name: "Edge", ms: 30 * MINUTE }]);
  });

  it("counts a long week in hours", () => {
    expect([0, 59 * MINUTE, 23 * HOUR + MINUTE, 35.5 * HOUR].map(hoursText)).toEqual(["0 min", "59 min", "23h 1m", "35h"]);
    // In a column the minutes have two figures.
    expect([0, 5 * MINUTE, 2 * HOUR + 5 * MINUTE, 23 * HOUR + 40 * MINUTE, 35.5 * HOUR].map(columnText)).toEqual(["0 min", "5 min", "2h 05m", "23h 40m", "35h"]);
  });

  it("draws the empty first day", async () => {
    const core = { readUsage: () => Promise.resolve(usage()) };
    const { container } = render(<ScreenTimeWidget size="L" calendar={calendar} core={core} />);
    await settle();
    expect(container.textContent).toContain("0 min");
    expect(container.textContent).toContain("It stays on this PC");
    fireEvent.click(screen.getByRole("button", { name: "Week" }));
    expect(container.textContent).toContain("Mon");
  });
});

describe("quick launcher", () => {
  const list = [app("Files", true), app("Mail", true), ...["Figma", "Chrome", "Spotify", "Notes"].map((name) => app(name))];

  it("shows the added ones, then the most used until today, then the dock's", () => {
    const used = usage(use(2, at(21, 9), 30), use(1, at(21, 10), 90), use(0, at(22, 9), 300));
    const names = (launch = launchStore.fresh()) => shownApps(launch, list, used, NOW).map(({ name }) => name);
    expect(names()).toEqual(["Chrome", "Spotify", "Files", "Mail"]);
    expect(names({ added: ["Notes", "Gone"], hidden: ["Spotify", "Mail"] })).toEqual(["Notes", "Chrome", "Files"]);
  });

  it("adds up to eight, and hides one it had put there by itself", () => {
    expect(turned({ added: [], hidden: ["a"] }, "a", false)).toEqual({ added: ["a"], hidden: [] });
    expect(turned({ added: ["a"], hidden: [] }, "b", true)).toEqual({ added: ["a"], hidden: ["b"] });
    const full = { added: Array.from({ length: MOST }, String), hidden: [] };
    expect(turned(full, "x", false)).toBe(full);
  });

  it("opens an app and changes which ones stand there", async () => {
    const open = vi.fn();
    const core = { takeKeyboard: vi.fn(), apps: { list: () => Promise.resolve(list), icon: () => Promise.resolve(null), open }, readUsage: () => Promise.resolve(null) };
    render(<LauncherWidget id={3} size="M" core={core} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Open Mail" }));
    expect(open).toHaveBeenCalledWith("Mail");
    fireEvent.click(screen.getByRole("button", { name: "Choose apps" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Find an app" }), { target: { value: "not" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Notes" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Find an app" }), { target: { value: "" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Files" }));
    fireEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.getAllByRole("button", { name: /^Open/ }).map((button) => button.title)).toEqual(["Notes", "Mail"]);
    expect(load(launchStore, 3)).toEqual({ added: ["Notes"], hidden: ["Files"] });
  });
});

describe("finding an app in a list", () => {
  // KD-174: on a Turkish PC the I of Instagram became ı.
  it("doesn't depend on the PC's language", async () => {
    const small = vi.spyOn(String.prototype, "toLocaleLowerCase").mockImplementation(function (this: string) {
      return this.replaceAll("I", "ı").replaceAll("İ", "i").toLowerCase();
    });
    const list = ["Instagram", "İstanbul Kart", "Ölçer"].map((name) => app(name));
    const core = { takeKeyboard: vi.fn(), apps: { list: () => Promise.resolve(list), icon: () => Promise.resolve(null), open: vi.fn() }, readUsage: () => Promise.resolve(null) };
    render(<LauncherWidget id={4} size="M" core={core} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Choose apps" }));
    for (const [words, name] of [["inst", "Instagram"], ["istanbul", "İstanbul Kart"], ["olcer", "Ölçer"]] as const) {
      fireEvent.change(screen.getByRole("textbox", { name: "Find an app" }), { target: { value: words } });
      expect(screen.getAllByRole("checkbox"), words).toEqual([screen.getByRole("checkbox", { name })]);
    }
    small.mockRestore();
  });
});

describe("search", () => {
  const hits = [found("app", "Notes"), found("app", "Notion"), found("file", "Release notes.docx", "Documents"), found("folder", "Notes", "Desktop"), found("setting", "Notifications")];

  const [notes, , release] = hits;

  it("puts one of each kind first where there is little room", () => {
    expect(fewOf(hits, 4).map(({ id }) => id)).toEqual(["app:Notes", "file:Release notes.docx", "setting:Notifications", "app:Notion"]);
    expect(sections(hits).map(({ title }) => title)).toEqual(["Apps", "Files", "Settings"]);
  });

  it("keeps the last five opened, the same one once", () => {
    let was = searchStore.fresh();
    for (const name of ["a", "b", "c", "d", "e", "f", "b"]) was = opened(was, found("file", name));
    expect(was.recent.map(({ name }) => name)).toEqual(["b", "f", "e", "d", "c"]);
    expect(searchStore.read({ recent: [{ id: 1 }, was.recent[0]], engine: "x" })).toEqual({ recent: [found("file", "b")], engine: "google" });
    expect(nextEngine("duckDuckGo")).toBe("google");
  });

  function core(files: Found[], quick: Found[] = [], all = true) {
    return { takeKeyboard: vi.fn(), find: { quick: vi.fn(() => Promise.resolve(quick)), files: vi.fn(() => Promise.resolve({ found: files, all })), open: vi.fn(), web: vi.fn() } } satisfies Partial<LocalCore>;
  }

  const type = (words: string) => {
    fireEvent.change(screen.getByRole("textbox"), { target: { value: words } });
  };
  const key = (name: string) => {
    fireEvent.keyDown(screen.getByRole("textbox"), { key: name });
  };

  it("opens what the arrow keys picked, and offers it again", async () => {
    const asked = core(release ? [release] : [], notes ? [notes] : []);
    render(<SearchWidget id={5} size="M" core={asked} />);
    type("note");
    await settle(200);
    key("ArrowDown");
    key("Enter");
    expect(asked.find.open).toHaveBeenCalledWith(release);
    expect(screen.getByRole<HTMLInputElement>("textbox").value).toBe("");
    fireEvent.click(screen.getByRole("button", { name: "Open Release notes.docx. Documents" }));
    expect(asked.find.open).toHaveBeenCalledTimes(2);
  });

  it("only looks on the web once nothing was found here", async () => {
    const asked = core([]);
    render(<SearchWidget id={5} size="M" core={asked} />);
    type("tide times");
    // The files haven't answered: Enter must not send the words anywhere.
    key("Enter");
    expect(asked.find.web).not.toHaveBeenCalled();
    await settle(200);
    key("Enter");
    expect(asked.find.web).toHaveBeenCalledWith("tide times", "google");
  });

  it.each(["S", "M", "L"] as const)("says so when not every file was searched, at %s (KD-261)", async (size) => {
    const said = /^(?:Too many files|Files\. Too many) to search them all\.$/u;
    const { rerender } = render(<SearchWidget key="all" id={5} size={size} core={core(release ? [release] : [])} />);
    const search = async () => {
      if (size === "S") fireEvent.click(screen.getByRole("button", { name: "Search this PC" }));
      type("note");
      await settle(200);
    };
    await search();
    expect(screen.queryByText(said)).toBeNull();
    rerender(<SearchWidget key="some" id={5} size={size} core={core(release ? [release] : [], hits, false)} />);
    await search();
    expect(screen.getByText(said)).toBeTruthy();
    // It takes a row's place, so it shows without scrolling.
    if (size !== "L") expect(screen.getAllByRole("button", { name: /^(?:Open|Search Google)/u })).toHaveLength(2);
    // At L it stands over the files, or on its own without one.
    else {
      rerender(<SearchWidget key="none" id={5} size={size} core={core([], [], false)} />);
      await search();
      expect(screen.getByText("Too many files to search them all.")).toBeTruthy();
    }
    type("");
    expect(screen.queryByText(said)).toBeNull();
  });

  it("asks for the files once typing rests", async () => {
    const asked = core([]);
    render(<SearchWidget id={5} size="L" core={asked} />);
    type("a");
    await settle(50);
    type("ab");
    await settle(200);
    expect(asked.find.files.mock.calls).toEqual([["ab"]]);
  });
});

describe("commands", () => {
  function core(muted: boolean | null = false) {
    let told: ((quiet: Quiet | null) => void) | undefined;
    const quiet = { on: false, windows: true, pending: false };
    return {
      takeKeyboard: vi.fn(),
      emptyBin: vi.fn(),
      oneShot: vi.fn(() => Promise.resolve(true)),
      mic: { read: () => Promise.resolve({ muted }), mute: vi.fn() },
      theme: { read: vi.fn((): Promise<{ dark: boolean | null }> => Promise.resolve({ dark: false })), set: vi.fn(() => Promise.resolve(true)) },
      quiet: {
        read: () => Promise.resolve(quiet),
        listen: (listener: (quiet: Quiet | null) => void) => {
          told = listener;
          return Promise.resolve(() => undefined);
        },
        set: vi.fn(),
      },
      setQuietUntil: vi.fn(),
      tell: (on: boolean) => told?.({ ...quiet, on }),
    };
  }
  const press = (name: string) => {
    fireEvent.click(screen.getByRole("button", { name }));
  };

  it("asks before it empties the bin", async () => {
    const shell = core();
    render(<CommandsWidget id={1} size="M" core={shell} />);
    press("Empty bin");
    expect(shell.emptyBin).not.toHaveBeenCalled();
    // The question goes away by itself.
    await settle(4_100);
    press("Empty bin");
    press("Empty the Recycle Bin for good? Press again");
    expect(shell.emptyBin).toHaveBeenCalledTimes(1);
  });

  it("says what came of a command", async () => {
    const shell = core();
    render(<CommandsWidget id={1} size="L" core={shell} />);
    shell.oneShot.mockResolvedValueOnce(false);
    press("Lock PC");
    await settle();
    expect(shell.oneShot).toHaveBeenCalledWith("lock");
    screen.getByRole("button", { name: "Lock PC. Couldn’t" });
    press("Clear copied");
    await settle();
    screen.getByRole("button", { name: "Clear copied. Done" });
  });

  it("shows the microphone's switch and turns it", async () => {
    const shell = core(true);
    render(<CommandsWidget id={1} size="M" core={shell} />);
    await settle();
    expect(screen.getByRole("button", { name: "Mute mic" }).getAttribute("aria-pressed")).toBe("true");
    press("Mute mic");
    expect(shell.mic.mute).toHaveBeenCalledWith(false);
  });

  it("switches Windows to dark and back", async () => {
    const shell = core();
    render(<CommandsWidget id={1} size="M" core={shell} />);
    await settle();
    const lit = () => screen.getByRole("button", { name: "Dark mode" }).getAttribute("aria-pressed");
    expect(lit()).toBe(null);
    press("Dark mode");
    expect(shell.theme.set).toHaveBeenLastCalledWith(true);
    expect(lit()).toBe("true");
    press("Dark mode");
    expect(shell.theme.set).toHaveBeenLastCalledWith(false);
    await settle();
    expect(lit()).toBe(null);
  });

  it("says so when Windows keeps its theme", async () => {
    const shell = core();
    shell.theme.set.mockResolvedValueOnce(false);
    render(<CommandsWidget id={1} size="M" core={shell} />);
    await settle();
    press("Dark mode");
    await settle();
    expect(screen.getByRole("button", { name: "Dark mode. Couldn’t" }).getAttribute("aria-pressed")).toBe(null);
    // A contrast theme has no light or dark.
    shell.theme.read.mockImplementation(() => Promise.resolve({ dark: null }));
    await settle(5_000);
    press("Dark mode");
    expect(shell.theme.set).toHaveBeenCalledTimes(1);
    screen.getByRole("button", { name: "Dark mode. Couldn’t" });
  });

  it("starts 25 quiet minutes and the Focus timer that is out", async () => {
    saveFocus(9, fresh(NOW));
    const shell = core();
    render(<CommandsWidget id={1} size="M" core={shell} />);
    await settle();
    press("Focus 25");
    expect(shell.setQuietUntil).toHaveBeenCalledWith(Date.now() + 25 * MINUTE, undefined);
    const timer = entry(9, Date.now());
    expect(timer && running(timer.focus)).toBe(true);
  });

  it("finds a command by name and runs nothing else", async () => {
    const shell = core();
    render(<CommandsWidget id={1} size="L" core={shell} />);
    const field = screen.getByRole("textbox", { name: "Find a command" });
    fireEvent.change(field, { target: { value: "del /q" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    expect(shell.oneShot).not.toHaveBeenCalled();
    fireEvent.change(field, { target: { value: "sleep" } });
    fireEvent.keyDown(field, { key: "Enter" });
    expect(shell.oneShot).toHaveBeenCalledWith("sleep");
  });
});

describe("in the dock", () => {
  it("each button of a tile does its own thing", async () => {
    const open = vi.fn();
    const core = { takeKeyboard: vi.fn(), searchCities: () => Promise.resolve([]), copyText: () => Promise.resolve(), apps: { list: () => Promise.resolve([app("Mail", true)]), icon: () => Promise.resolve(null), open } };
    render(<LocalTile kind="quickLauncher" id={1} calendar={calendar} core={core} frame={({ children }) => <div>{children}</div>} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Open Mail" }));
    expect(open).toHaveBeenCalledWith("Mail");
  });

  it("Search opens the dock's own, over its tile", () => {
    const openSearch = vi.fn();
    const core = { takeKeyboard: vi.fn(), searchCities: () => Promise.resolve([]), copyText: () => Promise.resolve(), openSearch };
    render(
      <LocalTile
        kind="search"
        id={1}
        calendar={calendar}
        core={core}
        frame={({ label, onPress, children }) => (
          <button aria-label={label} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );
    const tile = screen.getByRole("button", { name: "Search" });
    fireEvent.click(tile);
    expect(openSearch).toHaveBeenCalledWith(tile);
  });
});
