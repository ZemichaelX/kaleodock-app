import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, FeedFound, FeedPage_Serialize as FeedPage, WidgetSize } from "../../ipc/bindings";
import type { Reading } from "./core";
import { isFollowing, isSaved, linkOf, long, markRead, minutesOf, since } from "./feeds";
import type { FeedStories, Following, Saved } from "./feeds";
import { BLOGS, FEEDS_NOW as NOW, PAPERS, blogs, following, news, saved } from "./fixtures/feeds";
import { load, save } from "./keep";
import { quietOnlineCore } from "./quiet";
import { OnlineFace } from "./registry";
import { OnlineTile } from "./tiles";

const ID = 7;
const HOUR = 3_600_000;
const EN = ["en-US"];
const calendar = { locale: "en-US", hour12: false } as CalendarView;
const SIZES: WidgetSize[] = ["S", "M", "L"];
type Kind = "rssFeed" | "headlines" | "readLater";

/** The next reading is an hour away, by the widget's clock and by the computer's. */
function fake(answer: Reading<FeedStories> = blogs, found: FeedFound = { result: "notReached" }, page: FeedPage | null = null) {
  const feeds = {
    stories: vi.fn<(urls: string[]) => Promise<Reading<FeedStories>>>(() => Promise.resolve({ ...answer, nextMs: Math.max(Date.now(), NOW) + HOUR })),
    find: vi.fn<(address: string) => Promise<FeedFound>>(() => Promise.resolve(found)),
    page: vi.fn<(address: string) => Promise<FeedPage | null>>(() => Promise.resolve(page)),
    open: vi.fn(),
    backOnline: vi.fn(() => Promise.resolve()),
  };
  return { ...quietOnlineCore, feeds, takeKeyboard: vi.fn() };
}

const draw = (kind: Kind, size: WidgetSize, core = fake()) =>
  render(<OnlineFace id={ID} kind={kind} size={size} calendar={calendar} core={core} now={NOW} />);

const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole("button", { name }));
};
const paste = async (text: string) => {
  fireEvent.change(screen.getByRole("textbox"), { target: { value: text } });
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await Promise.resolve();
  });
};
const keptFeeds = (): Following | null => load(ID, isFollowing);
const keptLinks = (): string[] => (load(ID, isSaved)?.links ?? []).map((link) => link.title);

beforeEach(() => {
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("before anything is added", () => {
  it.each(SIZES.flatMap((size) => [["rssFeed", size], ["headlines", size], ["readLater", size]] as const))(
    "%s at %s goes nowhere, and offers a start",
    (kind, size) => {
      const core = fake();
      draw(kind, size, core);
      press(/^Add a/);
      expect(screen.getByRole("textbox")).toBe(document.activeElement);
      expect(core.takeKeyboard).toHaveBeenCalled();
      expect(core.feeds.stories).not.toHaveBeenCalled();
      expect(core.feeds.page).not.toHaveBeenCalled();
    },
  );
});

describe("RSS feed", () => {
  beforeEach(() => {
    save(ID, following(BLOGS));
  });

  it.each([
    ["S", "14"],
    ["S", "From 9 feeds you follow"],
    ["M", "14 new"],
    ["M", "12 more from 9 feeds"],
    ["L", "9 feeds"],
    ["L", "A backup you can read"],
  ] as const)("at %s says %s", async (size, words) => {
    draw("rssFeed", size);
    expect(await screen.findByText(words)).toBeTruthy();
  });

  it("opens a post, which is then read", async () => {
    const core = fake();
    draw("rssFeed", "M", core);
    fireEvent.click(await screen.findByText("Why I still keep notes in plain text"));
    expect(core.feeds.open).toHaveBeenCalledWith(blogs.value?.stories[0]?.link);
    expect(screen.getByText("13 new")).toBeTruthy();
    expect(screen.queryByText("Why I still keep notes in plain text")).toBeNull();
    expect(screen.getByText("Planting garlic before the first frost")).toBeTruthy();
  });

  it("reads each post as a phrase", async () => {
    draw("rssFeed", "M");
    expect(await screen.findByRole("button", { name: "New. A field guide to variable fonts. Notes on Type, 5h ago" })).toBeTruthy();
    cleanup();
    draw("rssFeed", "L");
    await screen.findByText("14 new");
    press("Mark all read");
    expect(screen.getByRole("button", { name: "A field guide to variable fonts. Notes on Type, 5h ago" })).toBeTruthy();
  });

  it("marks all as read, and still shows them", async () => {
    draw("rssFeed", "L");
    await screen.findByText("14 new");
    press("Mark all read");
    expect(screen.getByText("All read")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Mark all read" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByText("A field guide to variable fonts")).toBeTruthy();
    expect(keptFeeds()?.read).toHaveLength(14);
  });

  it("doesn't count what was posted long before the feed was added", async () => {
    save(ID, following(BLOGS, NOW + 5 * 24 * HOUR));
    draw("rssFeed", "M");
    // Posted in the seven days before.
    expect(await screen.findByText("5 new")).toBeTruthy();
  });

  it("says when its reading is old, and which feed is silent", async () => {
    const value = blogs.value ?? { feeds: [], stories: [] };
    draw("rssFeed", "M", fake({ ...blogs, health: "offline", updatedMs: NOW - 2 * HOUR }));
    expect(await screen.findByText("No answer, 2h old")).toBeTruthy();
    cleanup();
    const feeds = value.feeds.map((feed, at) => (at === 2 ? { ...feed, health: "offline" as const } : feed));
    draw("rssFeed", "L", fake({ ...blogs, value: { ...value, feeds } }));
    expect(await screen.findByText("1 of 9 feeds not reached")).toBeTruthy();
    press(/^RSS feed/);
    expect(screen.getByText("The Garden Log").parentElement?.textContent).toContain("Not reached");
    cleanup();
    draw("rssFeed", "S", fake({ ...blogs, value: null, health: "offline" }));
    expect(await screen.findByText("Can’t reach your feeds. Trying again soon.")).toBeTruthy();
  });

  it("adds a feed from a site's address", async () => {
    window.localStorage.clear();
    const core = fake(blogs, { result: "feed", url: "https://a.example/feed", title: "A log" });
    draw("rssFeed", "L", core);
    press("Add a feed");
    await paste(" a.example ");
    expect(core.feeds.find).toHaveBeenCalledWith(" a.example ");
    expect(screen.getByText("Added A log")).toBeTruthy();
    expect(keptFeeds()?.feeds).toMatchObject([{ url: "https://a.example/feed", title: "A log" }]);
    await paste("a.example");
    expect(screen.getByText("You follow that one already.")).toBeTruthy();
    press("Remove A log");
    expect(keptFeeds()?.feeds).toEqual([]);
  });

  it.each([
    ["noAddress", "That is not a web address."],
    ["notReached", "Not reached. Check the address."],
    ["noFeed", "There is no feed on that page."],
  ] as const)("says why one wasn't added: %s", async (result, words) => {
    draw("rssFeed", "M", fake(blogs, { result }));
    press(/^RSS feed/);
    await paste("something");
    expect(screen.getByText(words)).toBeTruthy();
    // What was typed stays, to be put right.
    expect(screen.getByRole<HTMLInputElement>("textbox").value).toBe("something");
  });

  it("stops at 30 feeds", async () => {
    save(ID, following(Array.from({ length: 30 }, (_, at) => `Feed ${String(at)}`)));
    const core = fake();
    draw("rssFeed", "M", core);
    press(/^RSS feed/);
    await paste("a.example");
    expect(screen.getByText("30 is the most. Remove one first.")).toBeTruthy();
    expect(core.feeds.find).not.toHaveBeenCalled();
  });
});

describe("Headlines", () => {
  it.each([
    ["S", "Ferry service adds late sailings for the holidays"],
    ["S", "Harbor Post, 12 min ago"],
    ["M", "The Meridian, 40 min ago"],
    ["M", "6 more in Top stories"],
    ["L", "From 3 sources you picked"],
  ] as const)("at %s says %s", async (size, words) => {
    save(ID, following(PAPERS));
    draw("headlines", size, fake(news));
    expect(await screen.findByText(words)).toBeTruthy();
  });

  it("keeps a list of sources for each section, and asks only for the one shown", async () => {
    save(ID, following(PAPERS));
    const core = fake(news, { result: "feed", url: "https://lab.example/feed", title: "Lab Notes" });
    draw("headlines", "L", core);
    await screen.findByText("From 3 sources you picked");
    fireEvent.click(screen.getByRole("radio", { name: "Science" }));
    expect(screen.getByText("No sources here yet. Press the heading to add one.")).toBeTruthy();
    press(/^Headlines/);
    await paste("lab.example");
    press("Back");
    expect(await screen.findByText("From 1 source you picked")).toBeTruthy();
    expect(core.feeds.stories.mock.calls.map(([urls]) => urls.length)).toEqual([3, 1]);
    // The same source may be in two sections; one is taken off at a time.
    fireEvent.click(screen.getByRole("radio", { name: "Top" }));
    press(/^Headlines/);
    await paste("lab.example");
    press("Remove Lab Notes");
    expect(keptFeeds()?.feeds.filter((feed) => feed.title === "Lab Notes")).toMatchObject([{ section: "science" }]);
  });

  it.each(SIZES)("reads each story as a phrase at %s", async (size) => {
    save(ID, following(PAPERS));
    draw("headlines", size, fake(news));
    const name = "Ferry service adds late sailings for the holidays. Harbor Post, 12 min ago";
    expect(await screen.findByRole("button", { name })).toBeTruthy();
  });

  it("opens a story", async () => {
    save(ID, following(PAPERS));
    const core = fake(news);
    draw("headlines", "S", core);
    fireEvent.click(await screen.findByText("Harbor Post, 12 min ago"));
    expect(core.feeds.open).toHaveBeenCalledWith(news.value?.stories[0]?.link);
  });
});

describe("Read later", () => {
  beforeEach(() => {
    save(ID, saved);
  });

  it.each([
    ["S", "About 48 min of reading"],
    ["M", "Notes on Type, 12 min read"],
    ["M", "5 more, about 36 min"],
    ["L", "About 48 min in all"],
  ] as const)("at %s says %s", (size, words) => {
    draw("readLater", size);
    expect(screen.getByText(words)).toBeTruthy();
  });

  it("reads each article as a phrase", () => {
    draw("readLater", "L");
    expect(screen.getByRole("button", { name: "How serif headlines came back. Notes on Type, 12 min read" })).toBeTruthy();
  });

  it("opens the next one, and puts it back in its place", () => {
    const core = fake();
    draw("readLater", "M", core);
    press("Read");
    expect(core.feeds.open).toHaveBeenCalledWith(saved.links[0]?.url);
    expect(keptLinks()[0]).toBe("How tides are predicted");
    press("Opened. Put it back");
    expect(load(ID, isSaved)).toEqual(saved);
    expect(screen.queryByText("Opened. Put it back")).toBeNull();
  });

  it("doesn't put back one that was added again in the meantime", async () => {
    const page = { url: saved.links[0]?.url ?? "", title: "How serif headlines came back", site: "Notes on Type", minutes: 12 };
    draw("readLater", "M", fake(blogs, undefined, page));
    press("Read");
    press(/^Read later/);
    await paste(page.url);
    press("Back");
    press("Opened. Put it back");
    expect(keptLinks()).toHaveLength(6);
  });

  it("stops offering to put it back after a while, even after the last one", () => {
    vi.useFakeTimers();
    save(ID, { links: saved.links.slice(0, 1) });
    draw("readLater", "L");
    press("Open next");
    expect(screen.getByText("That was the last one.")).toBeTruthy();
    act(() => {
      vi.advanceTimersByTime(20_000);
    });
    expect(screen.getByRole("button", { name: "Add a link" })).toBeTruthy();
  });

  it("saves a page with its title and length, at the end", async () => {
    const page = { url: "https://a.example/tides", title: "Tides", site: "A log", minutes: 65 };
    draw("readLater", "L", fake(blogs, undefined, page));
    press(/^Read later/);
    await paste("a.example/tides");
    expect(screen.getByText("Added Tides")).toBeTruthy();
    expect(screen.getByText("1h 5m")).toBeTruthy();
    expect(keptLinks().at(-1)).toBe("Tides");
    await paste("a.example/tides");
    expect(screen.getByText("That one is saved already.")).toBeTruthy();
    press("Remove Tides");
    expect(keptLinks()).toHaveLength(6);
  });

  it("keeps an address that isn't reached, and reads the page later", async () => {
    window.localStorage.clear();
    const away = { url: "https://www.a.example/tides?a=1", title: null, site: null, minutes: null };
    const core = fake(blogs, undefined, away);
    draw("readLater", "M", core);
    press("Add a link");
    await paste("www.a.example/tides?a=1");
    expect(keptLinks()).toEqual(["a.example/tides"]);
    core.feeds.page.mockResolvedValue({ ...away, title: "Tides", site: "A log", minutes: 4 });
    await act(async () => {
      window.dispatchEvent(new Event("online"));
      await Promise.resolve();
    });
    expect(keptLinks()).toEqual(["Tides"]);
    const asked = core.feeds.page.mock.calls.length;
    await act(async () => {
      window.dispatchEvent(new Event("online"));
      await Promise.resolve();
    });
    expect(core.feeds.page.mock.calls).toHaveLength(asked);
  });
});

describe("the dock's tiles", () => {
  const tile = (kind: Kind, core = fake()) =>
    render(
      <OnlineTile
        id={ID}
        kind={kind}
        calendar={calendar}
        core={core}
        now={NOW}
        frame={({ label, onPress, children }) => (
          <button type="button" aria-label={label} onClick={onPress}>
            {children}
          </button>
        )}
      />,
    );

  it("count what is new and saved, and follow the desktop's widget", async () => {
    save(ID, following(BLOGS));
    tile("rssFeed");
    expect(await screen.findByRole("button", { name: "RSS feed, 14 new" })).toBeTruthy();
    const links = blogs.value?.stories.map((story) => story.link) ?? [];
    act(() => {
      save(ID, markRead(following(BLOGS), links.slice(0, 4)));
      window.dispatchEvent(new StorageEvent("storage", { key: `kaleo.online.${String(ID)}` }));
    });
    expect(screen.getByRole("button", { name: "RSS feed, 10 new" })).toBeTruthy();
    cleanup();
    save(ID, saved);
    tile("readLater");
    expect(screen.getByRole("button", { name: "Read later, 6 saved" })).toBeTruthy();
  });

  it("show the top story and open it", async () => {
    save(ID, following(PAPERS));
    const core = fake(news);
    tile("headlines", core);
    fireEvent.click(await screen.findByText("12 min"));
    expect(core.feeds.open).toHaveBeenCalledOnce();
  });
});

describe("the words", () => {
  it("say how long ago something was", () => {
    const at = (hours: number, ago = false) => since(NOW - hours * HOUR, NOW, EN, ago);
    expect([0, -3, 0.2, 5, 28, 50, 400].map((hours) => at(hours))).toEqual([
      "Now",
      "Now",
      "12 min",
      "5h",
      "Yesterday",
      "2 days",
      "Dec 6",
    ]);
    expect([0, 0.2, 5, 28, 50, 400].map((hours) => at(hours, true))).toEqual([
      "just now",
      "12 min ago",
      "5h ago",
      "yesterday",
      "2 days ago",
      "Dec 6",
    ]);
  });

  it("add up what is known", () => {
    const [first] = saved.links;
    const links: Saved["links"] = first ? [first, { ...first, minutes: null }] : [];
    expect(minutesOf(links)).toBe(12);
    expect(minutesOf(links.slice(1))).toBeNull();
    expect([48, 60, 125].map(long)).toEqual(["48 min", "1h", "2h 5m"]);
  });

  it("title a page that has none by its address", () => {
    const page = { url: "https://www.a.example/b/?c", title: "", site: "a.example", minutes: null };
    expect(linkOf(page)).toMatchObject({ title: "a.example/b", bare: false });
  });

  it("refuse what isn't theirs", () => {
    for (const value of [null, 3, {}, { feeds: [{}], read: [], section: "top" }, { feeds: [], read: [], section: "x" }]) {
      expect(isFollowing(value)).toBe(false);
      expect(isSaved(value)).toBe(false);
    }
  });
});
