import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { badgeText, BellIcon, bellLabel } from "./BellIcon";
import { BellPanel, useBell, type BellCore, type NotificationsListCore } from "./BellPanel";
import type { Bell, Listed, ListView } from "./types";

const VIEW: ListView = {
  access: "allowed",
  quiet: false,
  groups: [
    {
      app: "Slack",
      source: null,
      items: [
        { key: { from: "windows", id: 8 }, title: "Maya in #launch", body: "Pricing page copy is in.", age: "2 min" },
        { key: { from: "windows", id: 7 }, title: "Daniel in #design", body: "New icons are up.", age: "18 min" },
      ],
    },
    {
      app: "Timer",
      source: "timer",
      items: [{ key: { from: "kaleo", id: 3 }, title: "Timer done", body: "4 min timer.", age: "1 h" }],
    },
  ],
};

function listCore(first: ListView | null = VIEW) {
  let hear: (() => void) | undefined;
  // The app counts its answers as it makes them.
  let count = 0;
  const made = {
    read: vi.fn<(fresh: boolean) => Promise<Listed | null>>(() =>
      Promise.resolve(first && { ...first, made: ++count }),
    ),
    listen: vi.fn((heard: () => void) => {
      hear = heard;
      return Promise.resolve(() => {
        hear = undefined;
      });
    }),
    dismiss: vi.fn(() => Promise.resolve()),
    clearAll: vi.fn(() => Promise.resolve()),
    closed: vi.fn(),
    setQuiet: vi.fn(),
    openSettings: vi.fn(),
    openAccess: vi.fn(),
  } satisfies NotificationsListCore;
  return {
    core: made,
    change: () => {
      hear?.();
    },
  };
}

const settle = () => act(() => Promise.resolve());

afterEach(() => {
  vi.useRealTimers();
});

describe("the bell's icon", () => {
  it("is the bell alone with nothing new", () => {
    const { container } = render(<BellIcon bell="none" />);
    expect(container.querySelector('[data-icon="bell"]')).not.toBeNull();
    expect(container.querySelector(".bell-badge")).toBeNull();
  });

  it("counts Kaleo's own on its badge, and stops at 9+", () => {
    const { container, rerender } = render(<BellIcon bell={{ unread: 3 }} />);
    expect(container.querySelector(".bell-badge")?.textContent).toBe("3");
    rerender(<BellIcon bell={{ unread: 12 }} />);
    expect(container.querySelector(".bell-badge")?.textContent).toBe("9+");
    expect(badgeText(1)).toBe("1");
    expect(badgeText(8)).toBe("8");
    expect(badgeText(9)).toBe("9+");
  });

  it("is struck through while Do Not Disturb is on, with no badge", () => {
    const { container } = render(<BellIcon bell="doNotDisturb" />);
    expect(container.querySelector('[data-icon="bell-off"]')).not.toBeNull();
    expect(container.querySelector('[data-icon="bell"]')).toBeNull();
    expect(container.querySelector(".bell-badge")).toBeNull();
  });

  it("says its state for a screen reader", () => {
    expect(bellLabel("none")).toBe("Notifications");
    expect(bellLabel({ unread: 1 })).toBe("Notifications, 1 new");
    expect(bellLabel({ unread: 4 })).toBe("Notifications, 4 new");
    expect(bellLabel("doNotDisturb")).toBe("Notifications, Do not disturb is on");
  });
});

describe("the bell's state for its tile", () => {
  function Tile({ core }: { core: BellCore }) {
    return <span data-testid="tile">{bellLabel(useBell(core))}</span>;
  }

  it("is read once and then heard", async () => {
    let hear: ((bell: Bell) => void) | undefined;
    const core: BellCore = {
      read: vi.fn(() => Promise.resolve<Bell>({ unread: 2 })),
      listen: vi.fn((heard: (bell: Bell) => void) => {
        hear = heard;
        return Promise.resolve(() => undefined);
      }),
    };
    render(<Tile core={core} />);
    await settle();
    expect(screen.getByTestId("tile").textContent).toBe("Notifications, 2 new");
    act(() => {
      hear?.("doNotDisturb");
    });
    expect(screen.getByTestId("tile").textContent).toBe("Notifications, Do not disturb is on");
    expect(core.read).toHaveBeenCalledTimes(1);
  });

  it("keeps what it heard over an older answer to its first read", async () => {
    let hear: ((bell: Bell) => void) | undefined;
    let answer: (bell: Bell) => void = () => undefined;
    const core: BellCore = {
      read: () => new Promise<Bell>((done) => (answer = done)),
      listen: (heard) => {
        hear = heard;
        return Promise.resolve(() => undefined);
      },
    };
    render(<Tile core={core} />);
    await settle();
    act(() => {
      hear?.({ unread: 1 });
    });
    await act(async () => {
      answer("none");
      await Promise.resolve();
    });
    expect(screen.getByTestId("tile").textContent).toBe("Notifications, 1 new");
  });
});

describe("the bell's list, when Windows is read", () => {
  it("reads Windows when it opens, and never on a timer", async () => {
    vi.useFakeTimers();
    const { core } = listCore();
    render(<BellPanel core={core} />);
    await settle();
    expect(core.read.mock.calls).toEqual([[true]]);
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60 * 60_000);
    });
    expect(core.read).toHaveBeenCalledTimes(1);
  });

  it("one of Kaleo's own that arrives while it is open is added without reading Windows", async () => {
    const { core, change } = listCore();
    render(<BellPanel core={core} />);
    await settle();
    act(change);
    await settle();
    expect(core.read.mock.calls).toEqual([[true], [false]]);
  });

  it("closing a group dismisses its notifications, Windows' too, and reads again", async () => {
    const { core } = listCore();
    render(<BellPanel core={core} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Dismiss Slack" }));
    await settle();
    await settle();
    expect(core.dismiss.mock.calls).toEqual([
      [
        [
          { from: "windows", id: 8 },
          { from: "windows", id: 7 },
        ],
      ],
    ]);
    expect(core.read.mock.calls).toEqual([[true], [true]]);
  });

  it("Clear all clears and reads again", async () => {
    const { core } = listCore();
    render(<BellPanel core={core} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: /Clear all/ }));
    await settle();
    await settle();
    expect(core.clearAll).toHaveBeenCalledTimes(1);
    expect(core.read.mock.calls).toEqual([[true], [true]]);
  });

  it("while Windows is still answering it shows Kaleo's own, never that access is off, and keeps the first read's answer", async () => {
    // KD-045. The first read is slow; one of Kaleo's own arrives meanwhile.
    const { core, change } = listCore();
    let windowsAnswers: ((view: Listed) => void) | undefined;
    core.read.mockImplementationOnce(() => new Promise<Listed>((done) => (windowsAnswers = done)));
    core.read.mockImplementationOnce(() =>
      Promise.resolve({ made: 1, access: null, quiet: false, groups: VIEW.groups.slice(1) }),
    );
    render(<BellPanel core={core} />);
    await settle();
    act(change);
    await settle();
    expect(core.read.mock.calls).toEqual([[true], [false]]);
    expect(screen.getByText("Timer done")).toBeTruthy();
    expect(screen.queryByText("Windows notifications show here once access is on.")).toBeNull();
    expect(screen.queryByText("All caught up")).toBeNull();
    // Windows answers: the first ask's answer is the newer one, and is kept.
    await act(async () => {
      windowsAnswers?.({ ...VIEW, made: 2 });
      await Promise.resolve();
    });
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
  });

  it("drops an answer the app made before the one it shows, when it arrives late", async () => {
    const { core, change } = listCore();
    const answers: ((view: Listed) => void)[] = [];
    core.read.mockImplementation(() => new Promise<Listed>((done) => answers.push(done)));
    render(<BellPanel core={core} />);
    await settle();
    act(change);
    await settle();
    expect(answers).toHaveLength(2);
    const older: Listed = { made: 1, access: "denied", quiet: false, groups: [] };
    // The second ask's answer was made later and arrives first.
    await act(async () => {
      answers[1]?.({ ...VIEW, made: 2 });
      await Promise.resolve();
    });
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
    // The older one arrives after it: the list stays as it is.
    await act(async () => {
      answers[0]?.(older);
      await Promise.resolve();
    });
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
    expect(screen.queryByText("Windows notifications show here once access is on.")).toBeNull();
  });

  it("asks nothing more once it has closed", async () => {
    // A read of Windows begun after the close would be held for nobody.
    const { core } = listCore();
    let dismissed: (() => void) | undefined;
    core.dismiss.mockImplementationOnce(() => new Promise<void>((done) => (dismissed = done)));
    const { unmount } = render(<BellPanel core={core} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Dismiss Slack" }));
    unmount();
    await act(async () => {
      dismissed?.();
      await Promise.resolve();
    });
    expect(core.read).toHaveBeenCalledTimes(1);
    expect(core.closed).toHaveBeenCalledTimes(1);
  });

  it("tells the core when it closes, and stops hearing", async () => {
    const { core, change } = listCore();
    const { unmount } = render(<BellPanel core={core} />);
    await settle();
    unmount();
    expect(core.closed).toHaveBeenCalledTimes(1);
    act(change);
    await settle();
    expect(core.read).toHaveBeenCalledTimes(1);
  });

  it("with access off it shows the way to Windows' page and never flips the switch", async () => {
    const { core } = listCore({ access: "denied", quiet: false, groups: [] });
    render(<BellPanel core={core} />);
    await settle();
    expect(screen.getByText("Windows notifications show here once access is on.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /notification/i }));
    expect(core.openAccess).toHaveBeenCalledTimes(1);
    expect(core.dismiss).not.toHaveBeenCalled();
    expect(core.clearAll).not.toHaveBeenCalled();
  });

  it("draws nothing before the first answer", () => {
    const { core } = listCore();
    core.read.mockImplementationOnce(() => new Promise<Listed>(() => undefined));
    const { container } = render(<BellPanel core={core} />);
    expect(container.firstChild).toBeNull();
  });
});
