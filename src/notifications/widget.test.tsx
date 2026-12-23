import { act, fireEvent, render, renderHook, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Frame } from "../widgets/local/tiles";
import { forgetIcons } from "../widgets/local/useIcon";
import { NotificationsTile } from "./NotificationsTile";
import { moreText, namesText, NotificationsWidget, timeWords } from "./NotificationsWidget";
import { useNotifications } from "./widgetCore";
import type { NotificationsCore } from "./widgetCore";
import type { WidgetRow, WidgetView } from "./types";

const CALENDAR = { locale: "en-GB", hour12: false };
/** 12 December 2026. */
const TODAY = { year: 2026, month: 11, date: 12 };
const at = (hour: number, minute: number, date = 12) => new Date(2026, 11, date, hour, minute).getTime();

function windows(id: number, app: string, title: string, body: string, atMs: number): WidgetRow {
  return { key: { from: "windows", id }, app, source: null, appId: `aumid:${app.toLowerCase()}`, title, body, atMs };
}

/** The design's seven (Figma 332:36969). */
const ROWS: WidgetRow[] = [
  windows(9, "Discord", "Daniel Okoye", "Are we still on for tonight?", at(21, 24)),
  windows(8, "Notion", "Weekly review", "Reminder for Sunday 10:00", at(21, 0)),
  windows(7, "Steam", "Download finished", "Your game is ready to play", at(20, 41)),
  windows(6, "Chrome", "Parcel desk", "Your parcel is out for delivery", at(17, 12)),
  windows(5, "Steam", "Friend online", "Maya is now playing", at(16, 2)),
  windows(4, "Chrome", "Calendar", "Stand-up in 10 minutes", at(9, 50)),
  windows(3, "Notion", "Comment", "Jo left a comment", at(9, 0)),
];

function view(over: Partial<WidgetView> = {}): WidgetView {
  return { access: "allowed", quiet: false, quietUntilMs: null, rows: ROWS, ...over };
}

function core(first: WidgetView | null = view()) {
  let changed: (() => void) | undefined;
  const made = {
    read: vi.fn<(fresh: boolean) => Promise<WidgetView | null>>(() => Promise.resolve(first)),
    listen: vi.fn((hear: () => void) => {
      changed = hear;
      return Promise.resolve(() => {
        changed = undefined;
      });
    }),
    clear: vi.fn(() => Promise.resolve()),
    openAccess: vi.fn(),
  } satisfies NotificationsCore;
  return {
    core: made,
    change: () => {
      changed?.();
    },
  };
}

function setVisible(visible: boolean) {
  Object.defineProperty(document, "visibilityState", { configurable: true, value: visible ? "visible" : "hidden" });
  document.dispatchEvent(new Event("visibilitychange"));
}

const settle = () => act(() => Promise.resolve());

beforeEach(() => {
  forgetIcons();
  Object.defineProperty(document, "visibilityState", { configurable: true, value: "visible" });
});

afterEach(() => {
  vi.useRealTimers();
});

describe("Notifications widget, the faces", () => {
  it("S is the count and the first three apps, each once", () => {
    const { core: made } = core();
    const { container } = render(<NotificationsWidget size="S" calendar={CALENDAR} core={made} view={view()} today={TODAY} />);
    expect(screen.getByRole("status").textContent).toContain("7new");
    const faces = container.querySelectorAll(".nw-faces > *");
    expect(Array.from(faces, (face) => face.textContent)).toEqual(["D", "N", "S"]);
  });

  it("M lists the latest two and names the apps of the rest", () => {
    const { core: made } = core();
    render(<NotificationsWidget size="M" calendar={CALENDAR} core={made} view={view()} today={TODAY} />);
    expect(screen.getByText("7 new")).toBeTruthy();
    const [first, second, ...more] = screen.getAllByRole("listitem");
    expect(more).toHaveLength(0);
    if (!first || !second) throw new Error("M lists two");
    expect(within(first).getByText("Daniel Okoye")).toBeTruthy();
    expect(within(first).getByText("21:24")).toBeTruthy();
    expect(within(second).getByText("Reminder for Sunday 10:00")).toBeTruthy();
    expect(screen.getByText("5 more from Steam, Chrome and Notion")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("L lists the latest four, counts the rest and has Clear all", () => {
    const { core: made } = core();
    render(<NotificationsWidget size="L" calendar={CALENDAR} core={made} view={view()} today={TODAY} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(4);
    expect(screen.getByText("Parcel desk")).toBeTruthy();
    expect(screen.queryByText("Friend online")).toBeNull();
    expect(screen.getByText("3 more from earlier")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Clear all notifications, in Windows too" }).textContent).toContain("Clear all");
    expect(screen.queryByText(/Do not disturb/)).toBeNull();
  });

  it("L says that Do not disturb holds alerts, with its end only where there is one", () => {
    const { core: made } = core();
    const { rerender } = render(
      <NotificationsWidget size="L" calendar={CALENDAR} core={made} view={view({ quiet: true })} today={TODAY} />,
    );
    expect(screen.getByText("Do not disturb holds alerts")).toBeTruthy();
    rerender(
      <NotificationsWidget
        size="L"
        calendar={CALENDAR}
        core={made}
        view={view({ quiet: true, quietUntilMs: at(22, 0) })}
        today={TODAY}
      />,
    );
    expect(screen.getByText("Do not disturb holds alerts until 22:00")).toBeTruthy();
  });

  it("with fewer than a size lists, nothing is counted as more", () => {
    const { core: made } = core();
    const two = view({ rows: ROWS.slice(0, 2) });
    const { rerender } = render(<NotificationsWidget size="M" calendar={CALENDAR} core={made} view={two} today={TODAY} />);
    expect(screen.getByText("2 new")).toBeTruthy();
    expect(screen.queryByText(/more from/)).toBeNull();
    rerender(<NotificationsWidget size="L" calendar={CALENDAR} core={made} view={two} today={TODAY} />);
    expect(screen.queryByText(/more from/)).toBeNull();
    expect(screen.getByRole("button", { name: /Clear all/ })).toBeTruthy();
  });

  it("with none, S counts 0 and M and L say so, without a chip or Clear all", () => {
    const { core: made } = core();
    const none = view({ rows: [] });
    const { rerender, container } = render(
      <NotificationsWidget size="S" calendar={CALENDAR} core={made} view={none} today={TODAY} />,
    );
    expect(screen.getByRole("status").textContent).toContain("0new");
    expect(container.querySelector(".nw-faces")).toBeNull();
    for (const size of ["M", "L"] as const) {
      rerender(<NotificationsWidget size={size} calendar={CALENDAR} core={made} view={none} today={TODAY} />);
      expect(screen.getByText("No new notifications.")).toBeTruthy();
      expect(screen.queryByText(/ new$/)).toBeNull();
      expect(screen.queryByRole("button")).toBeNull();
    }
  });

  it("one of Kaleo's own has its Kitset icon, and an app without an id its letter", () => {
    const { core: made } = core();
    const icon = vi.fn(() => Promise.resolve("data:image/png;base64,AA=="));
    const rows: WidgetRow[] = [
      { key: { from: "kaleo", id: 1 }, app: "Timer", source: "timer", appId: "", title: "Timer done", body: "4 min timer.", atMs: at(21, 0) },
      { key: { from: "windows", id: 2 }, app: "Old tool", source: null, appId: "", title: "Done", body: "Export finished", atMs: at(20, 0) },
    ];
    const { container } = render(
      <NotificationsWidget
        size="M"
        calendar={CALENDAR}
        core={{ ...made, apps: { list: () => Promise.resolve([]), icon, open: vi.fn() } }}
        view={view({ rows })}
        today={TODAY}
      />,
    );
    expect(container.querySelector(".nw-face .kd-icon")).not.toBeNull();
    expect(container.querySelector(".kl-app-letter")?.textContent).toContain("O");
    // Nothing is asked for an icon without an id.
    expect(icon).not.toHaveBeenCalled();
  });

  it("an app's own icon is read by its id", async () => {
    const { core: made } = core();
    const icon = vi.fn(() => Promise.resolve("data:image/png;base64,AA=="));
    const { container } = render(
      <NotificationsWidget
        size="M"
        calendar={CALENDAR}
        core={{ ...made, apps: { list: () => Promise.resolve([]), icon, open: vi.fn() } }}
        view={view({ rows: ROWS.slice(0, 1) })}
        today={TODAY}
      />,
    );
    await settle();
    expect(icon).toHaveBeenCalledWith("aumid:discord");
    expect(container.querySelector("img.kl-app-face")?.getAttribute("src")).toBe("data:image/png;base64,AA==");
  });

  it("the dock tile is the bell, the count and new, in the shell's frame", () => {
    const { core: made } = core();
    const labels: string[] = [];
    const frame: Frame = ({ label, children }) => {
      labels.push(label);
      return <span data-testid="pill">{children}</span>;
    };
    const { container, rerender } = render(<NotificationsTile core={made} frame={frame} view={view()} />);
    expect(container.querySelector(".dock-w-track")?.textContent).toBe("7");
    expect(container.querySelector(".dock-w-label")?.textContent).toBe("new");
    rerender(<NotificationsTile core={made} frame={frame} view={view({ access: "denied", rows: [] })} />);
    expect(container.querySelector(".dock-w-track")).toBeNull();
    expect(container.querySelector(".dock-w-label")?.textContent).toBe("Access off");
    expect(labels).toEqual(["Notifications, 7 new. Look again", "Notifications, access is off. Open notification settings"]);
  });

  it("the dock tile reads as the widget does", async () => {
    const { core: made, change } = core();
    const frame: Frame = ({ children }) => <span>{children}</span>;
    const { container } = render(<NotificationsTile core={made} frame={frame} />);
    await settle();
    expect(made.read.mock.calls).toEqual([[true]]);
    made.read.mockResolvedValueOnce(view({ rows: ROWS.slice(0, 3) }));
    act(change);
    await settle();
    expect(made.read.mock.calls).toEqual([[true], [false]]);
    expect(container.querySelector(".dock-w-track")?.textContent).toBe("3");
  });
});

describe("Notifications widget, access off", () => {
  it("each size says so and opens Windows' own page, and shows nothing else", () => {
    const { core: made } = core();
    const off = view({ access: "denied", rows: ROWS.slice(0, 1) });
    const { rerender } = render(<NotificationsWidget size="S" calendar={CALENDAR} core={made} view={off} today={TODAY} />);
    expect(screen.getByText("Windows notifications show here once access is on.")).toBeTruthy();
    // S says "Open settings"; a screen reader hears which settings.
    const small = screen.getByRole("button", { name: "Open notification settings" });
    expect(small.textContent).toBe("Open settings");
    fireEvent.click(small);
    expect(made.openAccess).toHaveBeenCalledTimes(1);
    for (const size of ["M", "L"] as const) {
      rerender(<NotificationsWidget size={size} calendar={CALENDAR} core={made} view={off} today={TODAY} />);
      expect(screen.getByText("Windows notifications show here once access is on.")).toBeTruthy();
      expect(screen.getByRole("button", { name: "Open notification settings" })).toBeTruthy();
      expect(screen.queryByRole("listitem")).toBeNull();
      expect(screen.queryByText(/ new$/)).toBeNull();
    }
    // Kaleo never flips the switch: the button is the only thing pressed.
    expect(made.clear).not.toHaveBeenCalled();
  });
});

describe("Notifications widget, when Windows is read", () => {
  it("reads Windows when it is made, and never on a timer", async () => {
    vi.useFakeTimers();
    const { core: made } = core();
    render(<NotificationsWidget size="L" calendar={CALENDAR} core={made} today={TODAY} />);
    await settle();
    expect(made.read.mock.calls).toEqual([[true]]);
    expect(screen.getByText("7 new")).toBeTruthy();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60 * 60_000);
    });
    expect(made.read).toHaveBeenCalledTimes(1);
  });

  it("reads Windows again when its page comes back into sight, not while it is covered", async () => {
    const { core: made } = core();
    render(<NotificationsWidget size="M" calendar={CALENDAR} core={made} today={TODAY} />);
    await settle();
    setVisible(false);
    await settle();
    expect(made.read).toHaveBeenCalledTimes(1);
    setVisible(true);
    await settle();
    expect(made.read.mock.calls).toEqual([[true], [true]]);
  });

  it("made while covered, it reads only once it is in sight", async () => {
    Object.defineProperty(document, "visibilityState", { configurable: true, value: "hidden" });
    const { core: made } = core();
    render(<NotificationsWidget size="M" calendar={CALENDAR} core={made} today={TODAY} />);
    await settle();
    expect(made.read).not.toHaveBeenCalled();
    setVisible(true);
    await settle();
    expect(made.read.mock.calls).toEqual([[true]]);
  });

  it("a change of Kaleo's own asks for the view without reading Windows", async () => {
    const { core: made, change } = core();
    render(<NotificationsWidget size="M" calendar={CALENDAR} core={made} today={TODAY} />);
    await settle();
    made.read.mockResolvedValueOnce(view({ rows: ROWS.slice(0, 3) }));
    act(change);
    await settle();
    expect(made.read.mock.calls).toEqual([[true], [false]]);
    expect(screen.getByText("3 new")).toBeTruthy();
  });

  it("Clear all clears what the widget held at the press, then reads Windows again", async () => {
    const { core: made } = core();
    render(<NotificationsWidget size="L" calendar={CALENDAR} core={made} today={TODAY} />);
    await settle();
    made.read.mockResolvedValueOnce(view({ rows: [] }));
    fireEvent.click(screen.getByRole("button", { name: /Clear all/ }));
    await settle();
    await settle();
    // All seven it counted, the three it did not list among them; nothing else.
    expect(made.clear).toHaveBeenCalledTimes(1);
    expect(made.clear.mock.calls[0]).toEqual([ROWS.map((row) => row.key)]);
    expect(made.read.mock.calls).toEqual([[true], [true]]);
    expect(screen.getByText("No new notifications.")).toBeTruthy();
  });

  it("an answer a later ask overtook is not shown", async () => {
    const { core: made, change } = core();
    let slow: (view: WidgetView) => void = () => undefined;
    made.read.mockImplementationOnce(() => new Promise<WidgetView>((done) => (slow = done)));
    render(<NotificationsWidget size="M" calendar={CALENDAR} core={made} today={TODAY} />);
    made.read.mockResolvedValueOnce(view({ rows: ROWS.slice(0, 2) }));
    act(change);
    await settle();
    expect(screen.getByText("2 new")).toBeTruthy();
    await act(async () => {
      slow(view());
      await Promise.resolve();
    });
    expect(screen.getByText("2 new")).toBeTruthy();
  });

  it("stops listening when it goes", async () => {
    const { core: made, change } = core();
    const { unmount } = render(<NotificationsWidget size="M" calendar={CALENDAR} core={made} today={TODAY} />);
    await settle();
    unmount();
    act(change);
    setVisible(true);
    await settle();
    expect(made.read).toHaveBeenCalledTimes(1);
  });

  it("before the first answer it shows its head and nothing made up", () => {
    const { core: made } = core();
    made.read.mockImplementationOnce(() => new Promise<WidgetView>(() => undefined));
    render(<NotificationsWidget size="L" calendar={CALENDAR} core={made} today={TODAY} />);
    expect(screen.getByText("Notifications")).toBeTruthy();
    expect(screen.queryByText(/new/)).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("Notifications widget, its words", () => {
  it("writes today's time the user's way, and an older one as its day", () => {
    const words = timeWords(CALENDAR);
    expect(words(at(21, 24), TODAY)).toBe("21:24");
    expect(words(at(9, 5), TODAY)).toBe("09:05");
    expect(words(at(23, 50, 11), TODAY)).toBe("11 Dec");
    expect(timeWords({ locale: "en-US", hour12: true })(at(21, 24), TODAY)).toMatch(/^9:24\sPM$/);
  });

  it("names up to three apps, then counts the others", () => {
    expect(namesText(["Steam"])).toBe("Steam");
    expect(namesText(["Steam", "Chrome"])).toBe("Steam and Chrome");
    expect(namesText(["Steam", "Chrome", "Notion"])).toBe("Steam, Chrome and Notion");
    expect(namesText(["Steam", "Chrome", "Notion", "Slack"])).toBe("Steam, Chrome and 2 other apps");
    expect(moreText(ROWS.slice(2))).toBe("5 more from Steam, Chrome and Notion");
    expect(moreText(ROWS.slice(6))).toBe("1 more from Notion");
  });
});

describe("a slow first read", () => {
  it("never says access is off before Windows has answered, and shows its answer", async () => {
    let answer: (view: WidgetView) => void = () => undefined;
    let hear: () => void = () => undefined;
    const core: NotificationsCore = {
      // Without a read of Windows yet, the core has no view to give.
      read: (fresh) => (fresh ? new Promise((done) => (answer = done)) : Promise.resolve(null)),
      listen: (next) => {
        hear = next;
        return Promise.resolve(() => undefined);
      },
      clear: () => undefined,
      openAccess: () => undefined,
    };
    const { result, unmount } = renderHook(() => useNotifications(core));
    // One of Kaleo's own arrives meanwhile.
    await act(async () => {
      hear();
      await Promise.resolve();
    });
    expect(result.current.view).toBeNull();
    const view: WidgetView = { access: "allowed", quiet: false, quietUntilMs: null, rows: [] };
    await act(async () => {
      answer(view);
      await Promise.resolve();
    });
    expect(result.current.view).toBe(view);
    unmount();
  });

  it("drops an answer older than the one shown", async () => {
    const answers: ((view: WidgetView) => void)[] = [];
    let hear: () => void = () => undefined;
    const core: NotificationsCore = {
      read: () => new Promise((done) => answers.push(done)),
      listen: (next) => {
        hear = next;
        return Promise.resolve(() => undefined);
      },
      clear: () => undefined,
      openAccess: () => undefined,
    };
    const { result } = renderHook(() => useNotifications(core));
    act(() => {
      hear();
    });
    const view = (quiet: boolean): WidgetView => ({ access: "allowed", quiet, quietUntilMs: null, rows: [] });
    await act(async () => {
      answers[1]?.(view(true));
      await Promise.resolve();
      answers[0]?.(view(false));
      await Promise.resolve();
    });
    expect(result.current.view?.quiet).toBe(true);
  });
});
