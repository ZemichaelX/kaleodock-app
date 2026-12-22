import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import { countText, sumsOf } from "./claude";
import { ClaudeWidget } from "./ClaudeWidget";
import type { ClaudeUse, LocalCore, Port, Repo } from "./core";
import { DevServersWidget } from "./DevServersWidget";
import { apartText, changedText, fromText, repoStore } from "./git";
import { GitWidget } from "./GitWidget";
import { devServers, freePorts, runningFor, wentAway } from "./ports";
import { PortsWidget } from "./PortsWidget";
import { load, save } from "./store";
import { LocalTile } from "./tiles";
import type { Frame } from "./tiles";
import { DAY, HOUR, MINUTE } from "./when";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
/** Tuesday. */
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();
const NOW = at(22, 21, 27);

const settle = (ms = 5) => act(() => vi.advanceTimersByTimeAsync(ms));
const copyText = () => Promise.resolve();

const repo = (more: Partial<Repo> = {}): Repo => ({
  name: "fieldnote-site",
  branch: "feat/search",
  loose: false,
  base: "main",
  apart: { ahead: 2, behind: 0 },
  changed: 1,
  files: [{ path: "src/search/index.ts", lines: { added: 42, removed: 8 } }],
  last: { title: "Rank results by recency", author: "Mara", mine: true, at: at(22, 21, 15) },
  ...more,
});

const port = (number: number, more: Partial<Port> = {}): Port => ({
  port: number,
  pid: 10_000 + number,
  program: "node",
  runs: "next dev",
  project: "fieldnote-site",
  since: NOW - 134 * MINUTE,
  kind: "web",
  dev: true,
  windows: false,
  locked: false,
  ...more,
});
const svchost = port(135, { program: "svchost", runs: null, dev: false, windows: true, locked: true, kind: "other" });

const frame: Frame = ({ label, onPress, children }) => (
  <button type="button" aria-label={label} onClick={onPress}>
    {children}
  </button>
);
const tile = (kind: Parameters<typeof LocalTile>[0]["kind"], core: Partial<LocalCore>) =>
  render(<LocalTile kind={kind} id={1} calendar={calendar} core={{ copyText, ...core } as LocalCore} frame={frame} now={NOW} />);

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(NOW);
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("git branch", () => {
  it("says how far a branch is from the main one", () => {
    expect(apartText(repo())).toBe("2 ahead");
    expect(apartText(repo({ apart: { ahead: 1, behind: 3 } }))).toBe("1 ahead, 3 behind");
    expect(apartText(repo({ apart: { ahead: 0, behind: 0 } }))).toBe("Even with main");
    expect(apartText(repo({ base: null, apart: null }))).toBeNull();
    expect(fromText(repo())).toBe("From main, 2 ahead, 0 behind");
    expect(fromText(repo({ branch: "main", base: "origin" }))).toBe("2 ahead of origin, 0 behind");
    expect(fromText(repo({ apart: null }))).toBe("From main, too far to count");
    expect(fromText(repo({ loose: true }))).toBe("Not on a branch");
    expect(changedText(repo({ changed: 0 }))).toBe("No changes");
    expect(changedText(repo({ changed: null }))).toBeNull();
  });

  it("follows the folder that was picked, and only that", async () => {
    const read = vi.fn((folders: string) => Promise.resolve(folders === "C:\\code\\site" ? { [folders]: repo() } : {}));
    const pick = vi.fn(() => Promise.resolve<string | null>(null));
    render(<GitWidget id={1} size="M" calendar={calendar} core={{ copyText, git: { read, pick } }} now={NOW} />);
    const choose = screen.getByRole("button", { name: "Choose folder" });
    fireEvent.click(choose);
    await settle();
    // Closed without a choice.
    expect(load(repoStore, 1).folder).toBeNull();
    expect(read).not.toHaveBeenCalled();
    pick.mockResolvedValue("C:\\code\\site");
    fireEvent.click(choose);
    await settle();
    expect(load(repoStore, 1).folder).toBe("C:\\code\\site");
    expect(read).toHaveBeenCalledWith("C:\\code\\site");
    expect(screen.getByText("feat/search")).toBeTruthy();
    expect(screen.getByText("21:15")).toBeTruthy();
  });

  it("says so when the folder has no repository", async () => {
    save(repoStore, 1, { folder: "C:\\gone" });
    render(<GitWidget id={1} size="M" calendar={calendar} core={{ copyText, git: { read: () => Promise.resolve({ "C:\\gone": null }), pick: () => Promise.resolve(null) } }} now={NOW} />);
    expect(screen.queryByRole("button")).toBeNull();
    await settle();
    expect(screen.getByText(/There is no Git project in that folder/)).toBeTruthy();
  });

  it("asks for the folders of all widgets in one reading", async () => {
    save(repoStore, 1, { folder: "a" });
    save(repoStore, 2, { folder: "b" });
    save(repoStore, 3, { folder: "a" });
    const read = vi.fn(() => Promise.resolve({ a: repo(), b: repo({ branch: "other" }) }));
    const core = { copyText, git: { read, pick: () => Promise.resolve(null) } };
    render(
      <>
        {[1, 2, 3].map((id) => (
          <GitWidget key={id} id={id} size="S" calendar={calendar} core={core} now={NOW} />
        ))}
      </>,
    );
    await settle(2500);
    expect(read).toHaveBeenLastCalledWith("a\nb");
    expect(screen.getAllByText("feat/search")).toHaveLength(2);
    expect(screen.getByText("other")).toBeTruthy();
  });

  it("lists what changed and copies the branch's name", async () => {
    const copied = vi.fn(() => Promise.resolve());
    render(<GitWidget id={1} size="L" calendar={calendar} core={{ copyText: copied }} repo={repo({ changed: 9 })} now={NOW} />);
    expect(screen.getByRole("listitem").textContent).toBe("src/search/index.ts+42−8");
    expect(screen.getByText("+8 more")).toBeTruthy();
    expect(screen.getByText("Last commit by you, 12 min ago")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Copy the branch’s name" }));
    await settle();
    expect(copied).toHaveBeenCalledWith("feat/search");
    expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();
  });

  it("copies the name from the dock", async () => {
    save(repoStore, 1, { folder: "a" });
    const copied = vi.fn(() => Promise.resolve());
    tile("gitBranch", { copyText: copied, git: { read: () => Promise.resolve({ a: repo() }), pick: () => Promise.resolve(null) } });
    await settle();
    const button = screen.getByRole("button", { name: "Git branch, feat/search, 2 ahead. Copy its name" });
    expect(button.textContent).toBe("feat/search+2");
    fireEvent.click(button);
    await settle();
    expect(copied).toHaveBeenCalledWith("feat/search");
  });
});

describe("dev servers", () => {
  it("knows which ports are a developer's", () => {
    const docker = port(4000, { program: "Docker", runs: null, locked: true });
    const all = [port(80), port(3000), docker, { ...docker, program: "WSL", pid: 9 }, port(6463, { dev: false }), port(9000), port(9001)];
    expect(devServers(all).map((one) => [one.port, one.program])).toEqual([
      [3000, "node"],
      [4000, "Docker"],
      [9000, "node"],
    ]);
  });

  it("says how long one runs", () => {
    expect([MINUTE - 1, 48 * MINUTE, 134 * MINUTE, DAY + HOUR, 3 * DAY].map((ms) => runningFor(NOW - ms, NOW))).toEqual(["just started", "48m", "2h 14m", "1 day", "3 days"]);
  });

  it("remembers one that stopped, until its port is taken again or an hour went by", () => {
    const [next, vite] = [port(3000), port(5173)];
    const gone = wentAway([next, vite], [next], [], NOW);
    expect(gone).toEqual([{ port: vite, at: NOW }]);
    expect(wentAway([next], [next], gone, NOW + 59 * MINUTE)).toEqual(gone);
    expect(wentAway([next], [next], gone, NOW + HOUR)).toEqual([]);
    // Started again, by another program.
    expect(wentAway([next], [next, port(5173, { pid: 7 })], gone, NOW)).toEqual([]);
  });

  it("opens a page, but not a database's", () => {
    const open = vi.fn();
    const core = { ports: { read: () => Promise.resolve(null), open, stop: () => Promise.resolve(true) } };
    render(<DevServersWidget size="M" calendar={calendar} core={core} fixed={{ ports: [port(3000), port(5432, { kind: "database" })] }} now={NOW} />);
    expect(screen.getAllByRole("button")).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Open localhost:3000" }));
    expect(open).toHaveBeenCalledWith(3000);
  });

  it("stops the servers on a second press, and leaves databases and Docker alone", async () => {
    let ports = [port(3000), port(5173), port(5432, { kind: "database" }), port(8080, { program: "Docker", runs: null, locked: true })];
    const stop = vi.fn((one: Port) => {
      ports = ports.filter((other) => other.port !== one.port);
      return Promise.resolve(true);
    });
    const core = { ports: { read: () => Promise.resolve([...ports]), open: vi.fn(), stop } };
    render(<DevServersWidget size="L" calendar={calendar} core={core} now={NOW} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Stop all" }));
    expect(stop).not.toHaveBeenCalled();
    // The question goes away by itself.
    await settle(4100);
    fireEvent.click(screen.getByRole("button", { name: "Stop all" }));
    fireEvent.click(screen.getByRole("button", { name: "Stop 2?" }));
    expect(stop.mock.calls.map(([one]) => one.port)).toEqual([3000, 5173]);
    await settle(2100);
    expect(screen.getByText("2 running")).toBeTruthy();
    expect(screen.getAllByText("stopped just now")).toHaveLength(2);
    expect(screen.queryByRole("button", { name: "Stop all" })).toBeNull();
  });

  it("opens the first page from the dock", async () => {
    const open = vi.fn();
    tile("devServers", { ports: { read: () => Promise.resolve([port(5432, { kind: "database" }), port(8080)]), open, stop: () => Promise.resolve(true) } });
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Dev servers, 2 running, next dev on port 8080. Open it" }));
    expect(open).toHaveBeenCalledWith(8080);
  });
});

describe("port monitor", () => {
  it("names free ports", () => {
    expect(freePorts([port(3000), port(8080)])).toEqual([5173, 8000]);
  });

  it("only counts Windows' own", () => {
    render(<PortsWidget size="L" core={{}} ports={[svchost, port(3000)]} />);
    expect(screen.getByText("1 open")).toBeTruthy();
    expect(screen.queryByText(/svchost/)).toBeNull();
    expect(screen.getByText("Common ports free: :5173, :8080. Windows has 1 open")).toBeTruthy();
  });

  it("asks before it stops a program, and says when Windows refused", async () => {
    const stop = vi.fn(() => Promise.resolve(false));
    const one = port(3000);
    render(<PortsWidget size="L" core={{ ports: { read: () => Promise.resolve(null), open: vi.fn(), stop } }} ports={[one]} />);
    fireEvent.click(screen.getByRole("button", { name: "Stop node, next dev on port 3000. Asks first" }));
    expect(stop).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Stop node, next dev on port 3000" }));
    await settle();
    expect(stop).toHaveBeenCalledExactlyOnceWith(one);
    expect(screen.getByText("Windows didn’t let node, next dev be stopped.")).toBeTruthy();
  });

  it("has no button for what can't be stopped from here", () => {
    render(<PortsWidget size="L" core={{}} ports={[port(5432, { program: "Docker", runs: null, locked: true }), port(9100, { program: "agent", runs: null, locked: true })]} />);
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.getByText("Stop it in Docker")).toBeTruthy();
    expect(screen.getByText("Not yours to stop")).toBeTruthy();
  });
});

describe("claude code usage", () => {
  const quarter = (when: number, tokens: number, cached = 0) => ({ at: when, tokens, cached });
  const used = (more: Partial<ClaudeUse> = {}): ClaudeUse => ({
    found: true,
    quarters: [quarter(at(14, 9), 9e5), quarter(at(20, 23, 45), 5e5), quarter(at(21, 0), 3e5), quarter(at(22, 9), 6e5, 5e6), quarter(at(22, 20), 8e5, 4e6)],
    block: { from: at(22, 18), to: at(22, 23), tokens: 8.68e5, cached: 4e6 },
    ...more,
  });

  it("writes counts short", () => {
    expect([0, 840, 1250, 868_400, 999_600, 1.42e6, 123.4e6, 1.2e9].map((count) => countText("en-GB", count))).toEqual(["0", "840", "1.3K", "868K", "1M", "1.4M", "123M", "1.2B"]);
  });

  it("adds up days and weeks on the PC's own clock", () => {
    const monday = sumsOf(used(), NOW, "en-GB", 0);
    expect(monday.today).toEqual({ tokens: 1.4e6, cached: 9e6 });
    expect([monday.week, monday.lastWeek]).toEqual([1.7e6, 1.4e6]);
    expect(monday.days.map(({ name }) => name).join(" ")).toBe("Wed Thu Fri Sat Sun Mon Tue");
    expect(monday.days.slice(-3).map(({ tokens }) => tokens)).toEqual([5e5, 3e5, 1.4e6]);
    // A week that starts on Sunday.
    expect(sumsOf(used(), NOW, "en-US", 6).week).toBe(2.2e6);
  });

  it("shows how far the five hours are, not a share of a plan", () => {
    render(<ClaudeWidget size="L" calendar={calendar} core={{}} use={used()} now={NOW} />);
    expect(screen.getByText("868K")).toBeTruthy();
    expect(screen.getByText("Resets about 23:00")).toBeTruthy();
    expect(screen.getByText("Last week 1.4M")).toBeTruthy();
    expect(screen.getByText("And 9M read again from its cache.")).toBeTruthy();
    expect(document.body.textContent).not.toContain("%");
  });

  it("says when it was never used here, or has no block going on", () => {
    const { unmount } = render(<ClaudeWidget size="S" calendar={calendar} core={{}} use={used({ found: false })} now={NOW} />);
    expect(screen.getByText("Not used on this PC yet.")).toBeTruthy();
    unmount();
    render(<ClaudeWidget size="S" calendar={calendar} core={{}} use={used({ block: null })} now={NOW} />);
    expect(screen.getByText("No block going on")).toBeTruthy();
  });

  it("has the block's tokens in the dock", async () => {
    tile("claudeCode", { readClaude: () => Promise.resolve(used()) });
    await settle();
    expect(screen.getByRole("button", { name: "Claude Code, 868K tokens in this 5-hour block, resets about 23:00" }).textContent).toBe("868K");
  });
});
