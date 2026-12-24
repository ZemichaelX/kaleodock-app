import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView } from "../../ipc/bindings";
import type { Export, ExportFolder, LocalCore } from "./core";
import { exportCount, exportSpeed, standing } from "./exports";
import { ExportsWidget } from "./ExportsWidget";
import { LocalTile } from "./tiles";

const calendar = { locale: "en-GB", hour12: false, firstDay: 0, firstWeek: 2 } as CalendarView;
const NOW = new Date(2026, 11, 22, 21, 27).getTime();
const at = (hours: number, minutes: number, day = 22) => new Date(2026, 11, day, hours, minutes).getTime();
const MB = 1024 ** 2;
const settle = () => act(async () => Promise.resolve());

const file = (id: number, more: Partial<Export> = {}): Export => ({
  id,
  name: `Trailer_v${String(id)}.mp4`,
  bytes: 412 * MB,
  speed: 18 * MB,
  state: "writing",
  started: at(21, 26),
  ended: 0,
  dismissed: false,
  ...more,
});
const done = (id: number, ended: number, more: Partial<Export> = {}) => file(id, { state: "done", speed: null, ended, ...more });

beforeEach(() => {
  vi.useFakeTimers({ now: NOW, toFake: ["Date"] });
});
afterEach(() => {
  vi.useRealTimers();
});

/** A core whose files and folders change by hand. */
function fake(all: Export[], folders: ExportFolder[] = [{ id: "C:\\Users\\sam\\Videos", name: "Videos", gone: false }]) {
  let hear: ((next: readonly Export[]) => void) | undefined;
  const exports = {
    read: () => Promise.resolve(all),
    listen: (listener: (next: readonly Export[]) => void) => {
      hear = listener;
      return Promise.resolve(() => undefined);
    },
    folders: vi.fn(() => Promise.resolve(folders)),
    addFolder: vi.fn(() => Promise.resolve()),
    removeFolder: vi.fn(() => Promise.resolve()),
    show: vi.fn(),
    dismiss: vi.fn(),
  } satisfies LocalCore["exports"];
  return {
    exports,
    tell: (next: Export[], to = folders) => {
      act(() => {
        folders = to;
        hear?.(next);
      });
    },
  };
}

describe("what stands in Export progress", () => {
  it("shows the newest one being written, and counts the others", () => {
    const { now, more, today } = standing([file(2), file(1), done(3, at(20, 0)), done(4, at(23, 0, 21))], NOW);
    expect([now?.id, more, today.map(({ id }) => id)]).toEqual([2, 1, [2, 1, 3]]);
  });

  it("keeps a done one for ten minutes, or until it is dismissed", () => {
    expect(standing([done(1, NOW - 9 * 60_000)], NOW).now?.id).toBe(1);
    expect(standing([done(1, NOW - 10 * 60_000)], NOW).now).toBeUndefined();
    expect(standing([done(1, NOW - 1000, { dismissed: true })], NOW)).toMatchObject({ now: undefined, today: [{ id: 1 }] });
  });

  it("writes speeds and counts", () => {
    expect(exportSpeed("en-GB", { speed: 18 * MB })).toBe("18 MB/s");
    expect(exportSpeed("en-GB", { speed: 0 })).toBe("0 MB/s");
    expect(exportSpeed("en-GB", { speed: null })).toBeNull();
    expect([exportCount(1), exportCount(3)]).toEqual(["1 export today", "3 exports today"]);
  });
});

describe("Export progress", () => {
  it("follows a file from Writing to Paused to Done, and never gives a percentage", async () => {
    const core = fake([file(1)]);
    render(<ExportsWidget size="M" calendar={calendar} core={core} />);
    await settle();
    const text = () => document.body.textContent;
    expect(text()).toContain("Writing");
    expect(text()).toContain("18 MB/s");
    expect(text()).toContain("Started 21:26, 1 export today");
    expect(document.querySelector(".kd-chip-dot")).toBeTruthy();
    core.tell([file(1, { state: "paused", speed: 0 })]);
    expect(text()).toContain("Paused");
    expect(document.querySelector(".kd-chip-dot")).toBeNull();
    core.tell([done(1, NOW)]);
    expect(text()).toContain("412 MB, done 21:27");
    expect(text()).not.toMatch(/%|left/);
    fireEvent.click(screen.getByRole("button", { name: "Open folder" }));
    expect(core.exports.show).toHaveBeenCalledWith(1);
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(core.exports.dismiss).toHaveBeenCalledWith(1);
    core.tell([done(1, NOW, { dismissed: true })]);
    await settle();
    expect(text()).toContain("1export today");
  });

  it("says how many more there are", () => {
    render(<ExportsWidget size="S" calendar={calendar} core={{}} exports={[file(3), file(2), file(1)]} now={NOW} />);
    expect(screen.getByText("+2 more")).toBeTruthy();
    expect(screen.getByText("Trailer_v3.mp4")).toBeTruthy();
  });

  it("lists today's at L, and shows one in its folder", () => {
    const core = fake([]);
    render(<ExportsWidget size="L" calendar={calendar} core={core} exports={[file(3), done(2, at(20, 52)), done(1, at(20, 48, 20))]} now={NOW} />);
    expect(screen.getByText("2 today")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Trailer_v2.mp4. Done 20:52, 412 MB. Show it in its folder" }));
    expect(core.exports.show).toHaveBeenCalledWith(2);
  });

  it("names the folders it watches, and changes them", async () => {
    const core = fake([]);
    render(<ExportsWidget size="M" calendar={calendar} core={core} />);
    await settle();
    await settle();
    expect(screen.getByText("A file shows up here while an app writes it to Videos.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Folders" }));
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Add a folder" }));
    expect(core.exports.addFolder).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Stop watching Videos" }));
    expect(core.exports.removeFolder).toHaveBeenCalledWith("C:\\Users\\sam\\Videos");
    core.tell([], [{ id: "E:\\Renders", name: "Renders", gone: true }]);
    await settle();
    expect(screen.getByText("Renders, not there")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Done" }));
    await settle();
    expect(screen.getByText("No folder to watch. Pick the one your apps export to.")).toBeTruthy();
  });

  it("asks for the folders once, not each second that a file grows", async () => {
    const core = fake([file(1)]);
    render(<ExportsWidget size="S" calendar={calendar} core={core} />);
    await settle();
    for (let second = 0; second < 5; second++) core.tell([file(1, { bytes: (500 + second) * MB })]);
    expect(core.exports.folders).not.toHaveBeenCalled();
  });
});

describe("its tile", () => {
  const tile = async (all: Export[]) => {
    const core = fake(all);
    render(
      <LocalTile
        kind="exportProgress"
        id={1}
        calendar={calendar}
        core={core as Partial<LocalCore> as LocalCore}
        now={NOW}
        frame={({ label, onPress, children }) => (
          <button type="button" aria-label={label} disabled={!onPress} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );
    await settle();
    return { core, button: screen.getByRole("button") };
  };

  it("has a live dot only while the file is written", async () => {
    const { core, button } = await tile([file(1)]);
    expect(button.getAttribute("aria-label")).toBe("Trailer_v1.mp4, 412 MB written, 18 MB/s");
    expect(button.querySelector(".kl-tile-dot")).toBeTruthy();
    core.tell([file(1, { state: "paused", speed: 0 })]);
    expect(button.querySelector(".kl-tile-dot")).toBeNull();
    expect(button.textContent).toBe("412 MBpaused");
  });

  it("opens the folder once it is done", async () => {
    const { core, button } = await tile([done(1, NOW)]);
    expect(button.textContent).toBe("412 MBdone");
    fireEvent.click(button);
    expect(core.exports.show).toHaveBeenCalledWith(1);
  });

  it("says so when there is nothing", async () => {
    expect((await tile([])).button.textContent).toBe("No exports yet");
  });
});
