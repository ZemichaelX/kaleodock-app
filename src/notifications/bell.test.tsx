import { act, fireEvent, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { badgeText, BellIcon, bellLabel } from "./BellIcon";
import { BellPanel, FIRST_HEIGHT, WITHOUT_WINDOWS_MS, useBell, type BellCore, type NotificationsListCore } from "./BellPanel";
import { forgetLastSizes, keepLastSize } from "./lastSize";
import { COMING_MS } from "./NotificationList";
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
  forgetLastSizes();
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

  it("while Windows is still answering it never shows Kaleo's own first, nor that access is off, and keeps the first read's answer", async () => {
    // KD-045, KD-416. The first read is slow; one of Kaleo's own arrives meanwhile.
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
    expect(screen.queryByText("Timer done")).toBeNull();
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

  it("shows whole, with no second ask, when Windows answers inside the wait", async () => {
    vi.useFakeTimers();
    const { core } = listCore();
    render(<BellPanel core={core} />);
    await settle();
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(WITHOUT_WINDOWS_MS * 4);
    });
    expect(core.read.mock.calls).toEqual([[true]]);
  });

  it("opens at once at the size it had last, with quiet rows, and what comes stands in its place (KD-416)", async () => {
    keepLastSize("notifications", { height: 612, count: 9 });
    const { core } = listCore();
    let windowsAnswers: ((view: Listed) => void) | undefined;
    core.read.mockImplementationOnce(() => new Promise<Listed>((done) => (windowsAnswers = done)));
    const { container } = render(<BellPanel core={core} quiet />);
    // Before any answer: the heading, the switch as the tray has it, the foot.
    const list = screen.getByRole("dialog", { name: "Notifications" });
    expect(list.style.height).toBe("612px");
    expect(list.getAttribute("aria-busy")).toBe("true");
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("true");
    fireEvent.click(screen.getByRole("switch"));
    expect(core.setQuiet).toHaveBeenCalledWith(false);
    const rows = container.querySelector(".note-waiting");
    expect(rows?.getAttribute("aria-hidden")).toBe("true");
    expect(rows?.textContent).toBe("");
    // Nothing can be cleared that hasn't been seen.
    fireEvent.click(screen.getByRole("button", { name: "Clear all" }));
    expect(core.clearAll).not.toHaveBeenCalled();
    await act(async () => {
      windowsAnswers?.({ ...VIEW, made: 1 });
      await Promise.resolve();
    });
    expect(screen.getByRole("dialog", { name: "Notifications" })).toBe(list);
    expect(list.style.height).toBe("");
    expect(list.hasAttribute("aria-busy")).toBe(false);
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
    expect(core.read.mock.calls).toEqual([[true]]);
  });

  it.each([
    ["the notifications", VIEW, ".note-groups"],
    ["All caught up", { access: "allowed", quiet: false, groups: [] } satisfies ListView, ".note-empty"],
    ["the line on access", { access: "denied", quiet: false, groups: [] } satisfies ListView, ".note-access"],
  ])("the quiet rows stay under what comes until it is on the screen: %s (KD-640)", async (_, view, what) => {
    vi.useFakeTimers();
    keepLastSize("notifications", { height: 612, count: 9 });
    const { core } = listCore();
    let windowsAnswers: ((view: Listed) => void) | undefined;
    core.read.mockImplementationOnce(() => new Promise<Listed>((done) => (windowsAnswers = done)));
    const { container } = render(<BellPanel core={core} />);
    const list = screen.getByRole("dialog", { name: "Notifications" });
    const rows = container.querySelector(".note-waiting");
    expect(rows).not.toBeNull();
    expect(list.getAttribute("data-coming")).toBeNull();
    await act(async () => {
      windowsAnswers?.({ ...view, made: 1 });
      await Promise.resolve();
    });
    // The answer is there and laid out: nothing on the screen may go for it yet.
    expect(container.querySelector(what)).not.toBeNull();
    expect(container.querySelector(".note-waiting")).toBe(rows);
    expect(list.getAttribute("data-coming")).toBe("under");
    // By the answer, not by the picture: the panel's size, busy and Clear all.
    expect(list.style.height).toBe("");
    expect(list.hasAttribute("aria-busy")).toBe(false);
    expect(screen.queryByRole<HTMLButtonElement>("button", { name: "Clear all" })?.disabled ?? false).toBe(false);
    // Painted: both change in the same step.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60);
    });
    expect(list.getAttribute("data-coming")).toBe("over");
    expect(container.querySelector(".note-waiting")).toBe(rows);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(COMING_MS);
    });
    expect(list.getAttribute("data-coming")).toBeNull();
    expect(container.querySelector(".note-waiting")).toBeNull();
    expect(container.querySelector(what)).not.toBeNull();
  });

  it("what comes and the quiet rows change over in one step, so together they are never faint (KD-640)", () => {
    const css = readFileSync("src/notifications/notifications.css", "utf8");
    const rule = (selector: string) =>
      css.split(`${selector} {`).slice(1).map((rest) => rest.split("}")[0]?.replace(/\s+/g, " ").trim());
    const [come] = rule(".note-list[data-coming] > :is(.note-groups, .note-empty, .note-access)");
    const [go] = rule(".note-list[data-coming] > .note-waiting");
    // Same length, same curve: as much as one has gone the other has come.
    const how = / animation: note-come (.+) both;$/.exec(come ?? "")?.[1];
    expect(how).toBeTruthy();
    // Named one by one: as few as `*` would lose to the two rules above.
    const every = ":is(.note-waiting, .note-groups, .note-empty, .note-access)";
    expect(go).toContain(` animation: note-go ${how ?? ""} both;`);
    expect(COMING_MS).toBeGreaterThanOrEqual(180);
    // Until it is painted both hold still at the start: the rows whole, and
    // over them the answer all but clear and yet drawn. At 0 a web view draws
    // it only once it is wanted, and nothing is there till then.
    expect(rule(`.note-list[data-coming="under"] > ${every}`)).toEqual(["animation-play-state: paused;"]);
    expect(css.replace(/\s+/g, " ")).toContain(
      "@keyframes note-come { from { opacity: 0.01; } } @keyframes note-go { from { opacity: 1; } }",
    );
    // Without the animation both are as they end: with reduced motion a
    // plain swap, in one step too.
    expect(come).not.toContain(" opacity: 0");
    expect(go).toContain(" opacity: 0;");
    expect(rule(`.note-list[data-coming="over"] > ${every}`)).toEqual(["animation: none;"]);
  });

  it("opens at a sensible height the first time, and without a foot where there was nothing last", () => {
    const { core } = listCore();
    core.read.mockImplementation(() => new Promise<Listed>(() => undefined));
    const first = render(<BellPanel core={core} />);
    expect(screen.getByRole("dialog").style.height).toBe(`${String(FIRST_HEIGHT)}px`);
    first.unmount();
    keepLastSize("notifications", { height: 196, count: 0 });
    render(<BellPanel core={core} />);
    expect(screen.getByRole("dialog").style.height).toBe("196px");
    expect(screen.queryByRole("button", { name: "Clear all" })).toBeNull();
  });

  it("goes on with Kaleo's own when Windows doesn't answer at all, and still takes a late answer", async () => {
    vi.useFakeTimers();
    const { core } = listCore();
    let windowsAnswers: ((view: Listed) => void) | undefined;
    core.read.mockImplementationOnce(() => new Promise<Listed>((done) => (windowsAnswers = done)));
    core.read.mockImplementationOnce(() =>
      Promise.resolve({ made: 1, access: null, quiet: false, groups: VIEW.groups.slice(1) }),
    );
    render(<BellPanel core={core} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(WITHOUT_WINDOWS_MS - 1);
    });
    expect(core.read.mock.calls).toEqual([[true]]);
    expect(screen.queryByText("Timer done")).toBeNull();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    // Asked without a read: Kaleo's own, and no word on access.
    expect(core.read.mock.calls).toEqual([[true], [false]]);
    expect(screen.getByText("Timer done")).toBeTruthy();
    expect(screen.queryByText("Windows notifications show here once access is on.")).toBeNull();
    await act(async () => {
      windowsAnswers?.({ ...VIEW, made: 2 });
      await Promise.resolve();
    });
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
    expect(core.read).toHaveBeenCalledTimes(2);
  });

  it("asks nothing at the end of the wait for a list that closed inside it", async () => {
    vi.useFakeTimers();
    const { core } = listCore();
    core.read.mockImplementationOnce(() => new Promise<Listed>(() => undefined));
    const { unmount } = render(<BellPanel core={core} />);
    unmount();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(WITHOUT_WINDOWS_MS * 2);
    });
    expect(core.read.mock.calls).toEqual([[true]]);
  });

  it("closed before Windows answers and opened again, the first opening's answer changes nothing (KD-416)", async () => {
    const { core } = listCore();
    const answers: ((view: Listed) => void)[] = [];
    core.read.mockImplementation(() => new Promise<Listed>((done) => answers.push(done)));
    const first = render(<BellPanel core={core} />);
    first.unmount();
    render(<BellPanel core={core} />);
    await act(async () => {
      answers[0]?.({ made: 9, access: "allowed", quiet: false, groups: [] });
      await Promise.resolve();
    });
    expect(screen.queryByText("All caught up")).toBeNull();
    expect(screen.getByRole("dialog").getAttribute("aria-busy")).toBe("true");
    await act(async () => {
      answers[1]?.({ ...VIEW, made: 10 });
      await Promise.resolve();
    });
    expect(screen.getByText("Maya in #launch")).toBeTruthy();
    expect(core.read.mock.calls).toEqual([[true], [true]]);
  });

  it("opened from the keyboard, the switch has the focus at once and keeps it when the list comes", async () => {
    // KD-086, KD-416.
    const { core } = listCore();
    let windowsAnswers: ((view: Listed) => void) | undefined;
    core.read.mockImplementationOnce(() => new Promise<Listed>((done) => (windowsAnswers = done)));
    render(<BellPanel core={core} takeFocus />);
    await settle();
    const control = screen.getByRole("switch");
    expect(document.activeElement).toBe(control);
    await act(async () => {
      windowsAnswers?.({ ...VIEW, made: 1 });
      await Promise.resolve();
    });
    expect(document.activeElement).toBe(control);
  });

  it("opened from the keyboard before the panel is on screen, the focus waits for the panel", async () => {
    const { core } = listCore();
    const { rerender } = render(<BellPanel core={core} />);
    await settle();
    expect(document.activeElement).toBe(document.body);
    rerender(<BellPanel core={core} takeFocus />);
    expect(document.activeElement).toBe(screen.getByRole("switch"));
  });
});
