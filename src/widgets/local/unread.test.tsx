import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Game, KeptList, LocalCore } from "./core";
import { LOCAL } from "./registry";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const hears = () => Promise.resolve(() => undefined);
const portal: Game = { id: "steam:620", name: "Portal 2", store: "steam", installing: false, played: null };

/** Each list with its widget: what the core answers is what an empty list gives. */
const KINDS = [
  ["pins", "pinnedFiles", /pinned files/],
  ["usage", "screenTime", /screen time/],
  ["played", "recentlyPlayed", /what you played/],
  ["exports", "exportProgress", /folders/],
  ["reference", "referenceImage", /reference image/],
  ["games", "sessionTimer", /game times/],
] as const;

function core(held: KeptList | null, playing = false) {
  const now = Date.now();
  const on = playing ? { id: portal.id, name: portal.name, from: now - 60 * 60_000, to: now } : null;
  return {
    unread: vi.fn((list: KeptList) => Promise.resolve(list === held)),
    files: { pinned: () => Promise.resolve({ files: [], coming: [], today: 0, todayBytes: 0, folder: null, off: false }), dropped: hears },
    readUsage: () => Promise.resolve({ apps: [], slots: [] }),
    readPlayed: () => Promise.resolve({ tracks: [], times: [] }),
    exports: { read: () => Promise.resolve([]), listen: hears, folders: () => Promise.resolve([]) },
    reference: { read: () => Promise.resolve({ name: null, key: "", opacity: 70, through: false, top: true, shown: true }), listen: hears, arm: () => Promise.resolve(true) },
    games: { listen: hears, read: () => Promise.resolve({ games: [portal], sessions: on ? [on] : [], playing: playing ? portal.id : null }), art: () => Promise.resolve(null) },
  } as unknown as LocalCore;
}

async function face(kind: (typeof KINDS)[number][1] | "gameLibrary", size: WidgetSize, from: LocalCore) {
  const { Face } = LOCAL[kind];
  const shown = render(<Face id={1} size={size} calendar={calendar} core={from} />);
  await act(() => vi.dynamicImportSettled());
  return shown;
}

afterEach(() => {
  window.localStorage.clear();
});

describe("a list another program holds", () => {
  it.each(KINDS.flatMap(([list, kind, words]) => (["S", "M", "L"] as const).map((size) => [kind, size, list, words] as const)))("%s in %s says so, with nothing to press", async (kind, size, list, words) => {
    await face(kind, size, core(list));
    const said = screen.getByRole("status").textContent;
    expect(said).toMatch(words);
    expect(said.includes("Quit Kaleo Dock and start it again")).toBe(size !== "S");
    expect(screen.queryAllByRole("button")).toEqual([]);
  });

  it.each(KINDS)("%s: the others don't say it of %s", async (list, kind) => {
    const from = core(null);
    await face(kind, "M", from);
    expect(from.unread).toHaveBeenCalledWith(list);
    expect(screen.queryByText(/Can't read/)).toBeNull();
  });

  it.each([...KINDS.filter(([, kind]) => kind !== "sessionTimer").map(([list, kind]) => [kind, list] as const), ["gameLibrary", "games"] as const])("%s says so in the dock", async (kind, list) => {
    const labels: string[] = [];
    render(
      <LocalTile
        kind={kind}
        id={1}
        calendar={calendar}
        core={core(list)}
        frame={({ label, children }) => {
          labels.push(label);
          return <div>{children}</div>;
        }}
      />,
    );
    await act(() => vi.dynamicImportSettled());
    expect(labels.at(-1)).toMatch(/can't (be )?read/i);
  });

  it("keeps the game that is open, and says it in place of the week", async () => {
    const { unmount } = await face("sessionTimer", "M", core("games", true));
    expect(screen.getByText("Portal 2")).toBeTruthy();
    expect(screen.queryByRole("status")).toBeNull();
    unmount();
    await face("sessionTimer", "L", core("games", true));
    expect(screen.getByRole("status").textContent).toMatch(/Can't read your game times/);
    expect(screen.queryByText("Longest")).toBeNull();
  });

  it("still starts the games, without a guess at when they were played", async () => {
    await face("gameLibrary", "L", core("games"));
    expect(screen.getByRole("button", { name: /Play Portal 2/ })).toBeTruthy();
    expect(screen.queryByText("Not played yet")).toBeNull();
  });
});
