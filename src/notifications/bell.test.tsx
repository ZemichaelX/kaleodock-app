import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { badgeText, BellIcon, bellLabel } from "./BellIcon";
import { BellPanel, useBell, type BellCore, type NotificationsListCore } from "./BellPanel";
import type { Bell, ListView } from "./types";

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
  const made = {
    read: vi.fn<(fresh: boolean) => Promise<ListView | null>>(() => Promise.resolve(first)),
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
    core.read.mockImplementationOnce(() => new Promise<ListView>(() => undefined));
    const { container } = render(<BellPanel core={core} />);
    expect(container.firstChild).toBeNull();
  });
});
