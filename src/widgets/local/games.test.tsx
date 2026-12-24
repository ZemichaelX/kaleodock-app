import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import type { Download, Game, GameArt, Games, GameSession, LocalCore } from "./core";
import { DownloadsWidget } from "./DownloadsWidget";
import { downloadWords, leftText, partText, percentOf } from "./downloads";
import { GamesWidget } from "./GamesWidget";
import { clockOf, forgetPictures, gameWords, lastSession, nextAfter, sinceDay, todayOf, weekOf } from "./games";
import { SessionWidget } from "./SessionWidget";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const MINUTE = 60_000;
const at = (hour: number, minute = 0, day = 22) => new Date(2026, 11, day, hour, minute).getTime();
// A Tuesday.
const NOW = at(21, 27);

const game = (id: string, more: Partial<Game> = {}): Game => ({ id, name: id, store: "steam", played: null, installing: false, ...more });
const session = (id: string, from: number, to: number): GameSession => ({ id, name: id, from, to });
const drift = game("Skyward Drift", { played: at(20, 10) });
const tide = game("Hollow Tide", { played: at(12, 0, 20) });
const ember = game("Ember Run", { installing: true });
const on: Games = {
  games: [tide, drift, ember],
  sessions: [session("Hollow Tide", at(23, 0, 21), at(1, 0)), session("Skyward Drift", at(20, 10), at(21, 26))],
  playing: "Skyward Drift",
};
const download = (id: string, more: Partial<Download> = {}): Download => ({ id, name: id, store: "steam", fresh: false, runs: false, paused: false, had: 0, wanted: 0, speed: null, ...more });
const MB = 1024 ** 2;

function core(first: Games, art: GameArt | null = null) {
  const hear = new Set<(games: Games | null) => void>();
  const start = vi.fn<(id: string) => void>();
  const openStore = vi.fn<NonNullable<LocalCore["openStore"]>>();
  return {
    start,
    openStore,
    tell: (games: Games) => {
      for (const listener of hear) listener(games);
    },
    core: {
      openStore,
      games: {
        read: () => Promise.resolve(first),
        listen: (listener: (games: Games | null) => void) => {
          hear.add(listener);
          return Promise.resolve(() => {
            hear.delete(listener);
          });
        },
        art: () => Promise.resolve(art),
        start,
      },
    },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
  forgetPictures();
});

afterEach(() => {
  vi.useRealTimers();
});

const settle = (ms = 20) => act(() => vi.advanceTimersByTimeAsync(ms));

describe("the times played", () => {
  it("runs up to now while the game is open", () => {
    expect(lastSession(on, NOW)).toMatchObject({ on: true, to: NOW });
    expect(lastSession({ ...on, playing: null }, NOW)).toMatchObject({ on: false, to: at(21, 26) });
    expect(lastSession({ ...on, sessions: [] }, NOW)).toBeNull();
    expect(clockOf(77 * MINUTE)).toBe("1:17");
    expect(clockOf(-5)).toBe("0:00");
  });

  it("splits a session at midnight", () => {
    const week = weekOf(on, NOW, 0);
    expect(week.days.map((day) => day.played / MINUTE)).toEqual([60, 137, 0, 0, 0, 0, 0]);
    expect(week.days.map((day) => day.today).indexOf(true)).toBe(1);
    expect(week.played).toBe(197 * MINUTE);
    expect(week.longest?.id).toBe("Hollow Tide");
    expect(week.average).toBe(98.5 * MINUTE);
    expect(todayOf(on, "Hollow Tide", NOW)).toBe(60 * MINUTE);
  });

  it("begins the week on the calendar's first day", () => {
    // Sunday: six after Monday.
    expect(new Date(weekOf(on, NOW, 6).days[0]?.from ?? 0).getDay()).toBe(0);
    expect(new Date(weekOf(on, NOW, 0).days[0]?.from ?? 0).getDay()).toBe(1);
    expect(weekOf(null, NOW, 0)).toMatchObject({ played: 0, longest: null, average: 0 });
  });

  it("says when a game was last played", () => {
    expect(sinceDay("en-GB", at(1), NOW)).toBe("Today");
    expect(sinceDay("en-GB", at(23, 59, 21), NOW)).toBe("Yesterday");
    expect(sinceDay("en-GB", at(12, 0, 20), NOW)).toBe("2 days ago");
    expect(sinceDay("en-GB", at(12, 0, 14), NOW)).toBe("Last week");
    expect(sinceDay("en-GB", at(12, 0, 1), NOW)).toBe("3 weeks ago");
    expect(sinceDay("en-GB", new Date(2026, 8, 14).getTime(), NOW)).toMatch(/^14 Sep/);
    expect(gameWords("en-GB", on, drift, NOW, false)).toBe("Playing now, 1h 17m today");
    expect(gameWords("en-GB", on, ember, NOW, false)).toBe("Installing");
    expect(gameWords("en-GB", on, game("x"), NOW, false)).toBe("Not played yet");
  });
});

describe("Game library", () => {
  it("shows the open game first and starts another", async () => {
    const { core: from, start, tell } = core(on);
    render(<GamesWidget size="L" calendar={calendar} core={from} />);
    await settle();
    expect(screen.getByRole("button", { name: "Go to Skyward Drift" })).toBeTruthy();
    const row = screen.getByRole<HTMLButtonElement>("button", { name: /Play Hollow Tide/ });
    fireEvent.click(row);
    expect(start).toHaveBeenCalledWith("Hollow Tide");
    expect(row.getAttribute("aria-disabled")).toBe("true");
    expect(row.disabled).toBe(false);
    fireEvent.click(row);
    expect(start).toHaveBeenCalledTimes(1);
    expect(row.textContent).toContain("Starting");
    // It runs: the word goes.
    await act(async () => {
      tell({ ...on, playing: "Hollow Tide", sessions: [...on.sessions, session("Hollow Tide", NOW, NOW)] });
      await Promise.resolve();
    });
    expect(screen.getByRole("button", { name: "Go to Hollow Tide" })).toBeTruthy();
    expect(screen.queryByText("Starting")).toBeNull();
  });

  it("gives the button back when a game doesn't start", async () => {
    const { core: from } = core({ ...on, playing: null });
    render(<GamesWidget size="S" calendar={calendar} core={from} />);
    await settle();
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByRole("button").getAttribute("aria-disabled")).toBe("true");
    await settle(20_000);
    await settle(1_000);
    expect(screen.getByRole("button").hasAttribute("aria-disabled")).toBe(false);
  });

  it("can't start a game that is still coming, and opens the store", async () => {
    const { core: from, openStore } = core(on);
    render(<GamesWidget size="L" calendar={calendar} core={from} />);
    await settle();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: /Ember Run/ }).disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Open Steam" }));
    expect(openStore).toHaveBeenCalledWith("steam", false);
  });

  it("shows pictures, icons and neither", async () => {
    const wide = core(on, { url: "data:image/jpeg;base64,AA", icon: false });
    const { container, unmount } = render(<GamesWidget size="M" calendar={calendar} core={wide.core} />);
    await settle();
    expect(container.querySelectorAll("img.kl-cover")).toHaveLength(3);
    unmount();
    forgetPictures();
    const icon = render(<GamesWidget size="M" calendar={calendar} core={core(on, { url: "data:image/png;base64,AA", icon: true }).core} />);
    await settle();
    expect(icon.container.querySelectorAll("img.kl-app-icon")).toHaveLength(3);
  });

  it("says so without games", () => {
    render(<GamesWidget size="M" calendar={calendar} core={{}} games={{ games: [], sessions: [], playing: null }} now={NOW} />);
    expect(screen.getByText(/^No games on this PC yet/)).toBeTruthy();
  });
});

describe("Session timer", () => {
  it("counts by the minute and says when a break is due", async () => {
    render(<SessionWidget id={1} size="M" calendar={calendar} core={core(on).core} />);
    await settle();
    expect(screen.getByText("1:17")).toBeTruthy();
    expect(screen.getByText("Break at 22:10")).toBeTruthy();
    vi.setSystemTime(at(22, 9));
    await settle(61_000);
    expect(screen.getByText("2:00")).toBeTruthy();
    expect(screen.getByText("Break, 2h is up")).toBeTruthy();
  });

  it("goes round the lengths before a break and keeps the choice", async () => {
    const { unmount } = render(<SessionWidget id={1} size="M" calendar={calendar} core={{}} games={on} now={NOW} />);
    fireEvent.click(screen.getByRole("button", { name: "Break at 22:10. Change to 3h" }));
    expect(screen.getByText("Break at 23:10")).toBeTruthy();
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("Break, 1h is up")).toBeTruthy();
    await settle();
    unmount();
    render(<SessionWidget id={1} size="M" calendar={calendar} core={{}} games={on} now={NOW} />);
    expect(screen.getByText("Break, 1h is up")).toBeTruthy();
    expect(nextAfter({ after: 60 }).after).toBe(90);
  });

  it("shows the last session when no game is open", () => {
    const { rerender } = render(<SessionWidget id={1} size="S" calendar={calendar} core={{}} games={{ ...on, playing: null }} now={NOW} />);
    expect(screen.getByText("Last session")).toBeTruthy();
    expect(screen.getByText("Skyward Drift, ended 21:26")).toBeTruthy();
    rerender(<SessionWidget id={1} size="S" calendar={calendar} core={{}} games={{ ...on, sessions: [], playing: null }} now={NOW} />);
    expect(screen.getByText("Counts from when you open a game.")).toBeTruthy();
  });

  it("keeps the time in sight behind a name too long for the widget", () => {
    const name = "Donaudampfschifffahrtsgesellschaftssimulator";
    const long: Games = { games: [game(name)], sessions: [session(name, at(20, 10), NOW)], playing: name };
    for (const [size, cut, words] of [
      ["S", name, "Since 20:10"],
      ["L", `${name},`, " since 20:10"],
    ] as const) {
      const { unmount } = render(<SessionWidget id={1} size={size} calendar={calendar} core={core(long).core} games={long} now={NOW} />);
      expect(screen.getByText(cut).className).toContain("kl-cut");
      expect(screen.getByText(words, { normalizer: (text) => text }).className).not.toContain("kl-cut");
      unmount();
    }
  });

  it("names each day of the week for a screen reader", () => {
    render(<SessionWidget id={1} size="L" calendar={calendar} core={{}} games={on} now={NOW} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(7);
    expect(screen.getByRole("listitem", { name: "Tuesday, 2h 17m" })).toBeTruthy();
    expect(screen.getByText("This week, 3h 17m")).toBeTruthy();
  });
});

describe("Download queue", () => {
  const north = download("Northbound", { runs: true, had: 2150 * MB, wanted: 3480 * MB, speed: 48 * MB });

  it("writes how far it is and how long it takes", () => {
    expect(percentOf(north)).toBe(61);
    expect(percentOf(download("x", { had: 999, wanted: 1000 }))).toBe(99);
    expect(percentOf(download("x"))).toBeNull();
    expect(partText("en-GB", north)).toBe("2.1 of 3.4 GB");
    expect(partText("en-GB", { ...north, had: 820 * MB })).toBe("820 MB of 3.4 GB");
    expect(leftText(north)).toBe("30s");
    expect(leftText({ ...north, speed: 2 * MB })).toBe("12 min");
    expect(leftText({ ...north, speed: 1 })).toBeNull();
    expect(leftText({ ...north, speed: null })).toBeNull();
    expect(downloadWords("en-GB", download("x", { wanted: 820 * MB }))).toBe("Queued, 820 MB");
    expect(downloadWords("en-GB", download("x", { store: "epic" }))).toBe("In Epic Games");
  });

  it("opens the store's downloads", () => {
    const { core: from, openStore } = core(on);
    render(<DownloadsWidget size="L" calendar={calendar} core={from} downloads={[north, download("Ember Run", { fresh: true })]} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(screen.getByText("48 MB/s")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open in Steam" }));
    expect(openStore).toHaveBeenCalledWith("steam", true);
  });

  it("follows the download", async () => {
    // Off the beat the readings keep, or the second one comes at once.
    vi.setSystemTime(Date.now() + 500);
    let had = 1000;
    const readDownloads = vi.fn(() => Promise.resolve([download("Northbound", { runs: true, had: (had += 1000) * MB, wanted: 10_000 * MB })]));
    render(<DownloadsWidget size="S" calendar={calendar} core={{ readDownloads }} />);
    await settle();
    expect(screen.getByText("20")).toBeTruthy();
    await settle(1_600);
    expect(screen.getByText("30")).toBeTruthy();
  });

  it("says so when nothing comes", () => {
    render(<DownloadsWidget size="S" calendar={calendar} core={{}} downloads={[]} />);
    expect(screen.getByText("No games are downloading.")).toBeTruthy();
  });
});

describe("in the dock", () => {
  const frame = ({ label, onPress, children }: { label: string; onPress?: () => void; children: React.ReactNode }) =>
    onPress ? (
      <button type="button" aria-label={label} onClick={onPress}>
        {children}
      </button>
    ) : (
      <div aria-label={label}>{children}</div>
    );

  it("shows the session, the game and the download", async () => {
    const { core: from, start, openStore } = core(on);
    const all = { ...from, readDownloads: () => Promise.resolve([download("Northbound", { runs: true, had: 62, wanted: 100 })]) } as unknown as LocalCore;
    render(
      <>
        <LocalTile kind="sessionTimer" id={1} calendar={calendar} core={all} frame={frame} />
        <LocalTile kind="gameLibrary" id={2} calendar={calendar} core={all} frame={frame} />
        <LocalTile kind="downloadQueue" id={3} calendar={calendar} core={all} frame={frame} />
      </>,
    );
    await settle();
    expect(screen.getByLabelText("Session timer, Skyward Drift, 1h 17m")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /^Go to Skyward Drift/ }));
    expect(start).toHaveBeenCalledWith("Skyward Drift");
    expect(screen.getByText("62%")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /^Download queue/ }));
    expect(openStore).toHaveBeenCalledWith("steam", true);
  });
});
