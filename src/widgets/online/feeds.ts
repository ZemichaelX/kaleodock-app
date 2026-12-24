// What RSS feed, Headlines and Read later keep, and how they write times.
import type {
  FeedFound,
  FeedHealth,
  FeedPage_Serialize as FeedPage,
  FeedStories_Serialize as FeedStories,
  FeedStory_Serialize as FeedStory,
} from "../../ipc/bindings";
import { useMemo } from "react";
import { useOnline } from "./core";
import type { Reading } from "./core";
import { useKept } from "./keep";
import { plural } from "./words";
import { dates } from "../../zone/dates";

export type { FeedStories, FeedStory };

/** The way to the feeds and pages the user follows (src-tauri/src/online/feeds.rs). */
export interface FeedsCore {
  stories: (urls: string[]) => Promise<Reading<FeedStories>>;
  find: (address: string) => Promise<FeedFound>;
  page: (address: string) => Promise<FeedPage | null>;
  open: (url: string) => void;
  backOnline: () => Promise<unknown>;
}

const DAY = 24 * 3_600_000;
/** The most feeds of one widget (kaleo-core online/feeds_service.rs `MOST_FEEDS`). */
export const MOST_FEEDS = 30;
/** The most links kept to read later. */
export const MOST_LINKS = 100;
const MOST_READ = 1000;

/** Headlines' sections (Figma 331:35372). */
export const SECTIONS = [
  ["top", "Top"],
  ["local", "Local"],
  ["science", "Science"],
] as const;
export type Section = (typeof SECTIONS)[number][0];

export interface Follow {
  url: string;
  title: string;
  /** When it was added, ms since 1970: older stories than its last week aren't new. */
  since: number;
  section: Section;
}

export interface Following {
  feeds: Follow[];
  /** The stories opened or marked as read, by their page, latest first. */
  read: string[];
  /** The section Headlines shows at L. */
  section: Section;
}

export const FOLLOWING: Following = { feeds: [], read: [], section: "top" };

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null;
const isSection = (value: unknown): value is Section => SECTIONS.some(([section]) => section === value);

export function isFollowing(value: unknown): value is Following {
  return (
    isObject(value) &&
    isSection(value.section) &&
    Array.isArray(value.read) &&
    value.read.every((link) => typeof link === "string") &&
    Array.isArray(value.feeds) &&
    value.feeds.every(
      (feed) =>
        isObject(feed) &&
        typeof feed.url === "string" &&
        typeof feed.title === "string" &&
        typeof feed.since === "number" &&
        isSection(feed.section),
    )
  );
}

export const isNew = (story: FeedStory, following: Following, url: string | undefined): boolean => {
  const since = following.feeds.find((feed) => feed.url === url)?.since ?? 0;
  return !following.read.includes(story.link) && (story.at === null || story.at > since - 7 * DAY);
};

export function markRead(following: Following, links: readonly string[]): Following {
  return { ...following, read: [...new Set([...links, ...following.read])].slice(0, MOST_READ) };
}

/** Adds a feed, from now on. */
export function follow(following: Following, { url, title }: { url: string; title: string }, section: Section): Following {
  return { ...following, feeds: [...following.feeds, { url, title, section, since: Date.now() }] };
}

/**
 * What a feed widget follows, and its stories; the dock's tile reads the
 * same. `which` is Headlines' section: one of them, or the one picked.
 */
export function useFeeds(id: number, core: FeedsCore, which: Section | "picked" | null) {
  const [following, change] = useKept(id, isFollowing, FOLLOWING);
  const only = which === "picked" ? following.section : which;
  // One string, so that the question stays the same while the feeds do.
  const asked = following.feeds
    .filter((feed) => only === null || feed.section === only)
    .map((feed) => feed.url)
    .join("\n");
  const read = useMemo(() => (asked === "" ? null : () => core.stories(asked.split("\n"))), [asked, core]);
  const reading = useOnline(read, core.backOnline);
  const stories = reading?.value?.stories ?? [];
  const fresh = stories.filter((story) => isNew(story, following, reading?.value?.feeds[story.feed]?.url));
  return { following, change, reading, stories, fresh, count: asked === "" ? 0 : asked.split("\n").length };
}

/** "1 of 9 feeds not reached", or null while all of them answer. */
export function silent(feeds: readonly FeedHealth[], what: string): string | null {
  const away = feeds.filter(({ health }) => health !== "good").length;
  return away === 0
    ? null
    : `${String(away)} of ${String(feeds.length)} ${plural(feeds.length, what)} not reached`;
}

export interface Link {
  url: string;
  title: string;
  site: string;
  /** How long it takes to read; null when the page doesn't tell. */
  minutes: number | null;
  /** Its page wasn't reached yet, so there is only the address. */
  bare: boolean;
}

export interface Saved {
  links: Link[];
}

export const NOTHING_SAVED: Saved = { links: [] };

export function isSaved(value: unknown): value is Saved {
  return (
    isObject(value) &&
    Array.isArray(value.links) &&
    value.links.every(
      (link) =>
        isObject(link) &&
        typeof link.url === "string" &&
        typeof link.title === "string" &&
        typeof link.site === "string" &&
        (link.minutes === null || typeof link.minutes === "number") &&
        typeof link.bare === "boolean",
    )
  );
}

/** An address as a title, until the page says its own. */
const short = (url: string): string => url.replace(/^https?:\/\/(www\.)?/, "").replace(/[?#].*$/, "").replace(/\/$/, "");

export function linkOf(page: FeedPage): Link {
  const address = short(page.url);
  return {
    url: page.url,
    title: page.title === null || page.title === "" ? address : page.title,
    site: page.site ?? address.replace(/\/.*$/, ""),
    minutes: page.minutes,
    bare: page.title === null,
  };
}

/** How long the ones that tell take together; null when none does. */
export function minutesOf(links: readonly Link[]): number | null {
  const known = links.filter((link) => link.minutes !== null);
  return known.length === 0 ? null : known.reduce((sum, link) => sum + (link.minutes ?? 0), 0);
}

/** "48 min", "2 h 5 min". */
export function long(minutes: number): string {
  if (minutes < 60) return `${String(minutes)} min`;
  const rest = minutes % 60;
  return `${String(Math.floor(minutes / 60))} h${rest === 0 ? "" : ` ${String(rest)} min`}`;
}

/** Midnights between two times, on this PC's clock. */
function nights(then: number, now: number): number {
  const day = (at: number) => {
    const date = new Date(at);
    return Date.UTC(date.getFullYear(), date.getMonth(), date.getDate());
  };
  return Math.round((day(now) - day(then)) / DAY);
}

/**
 * "12 min", "5h", "Yesterday", "2 days", "Dec 3"; "Now" under a minute, and
 * for a feed whose clock is ahead. `ago` writes it into a line: "5h ago".
 */
export function since(at: number, now: number, locales: string[], ago = false): string {
  const minutes = Math.floor((now - at) / 60_000);
  const past = (words: string) => (ago ? `${words} ago` : words);
  if (minutes < 1) return ago ? "just now" : "Now";
  if (minutes < 60) return past(`${String(minutes)} min`);
  const days = nights(at, now);
  if (days === 0 || minutes < 12 * 60) return past(`${String(Math.floor(minutes / 60))}h`);
  if (days === 1) return ago ? "yesterday" : "Yesterday";
  if (days < 7) return past(`${String(days)} days`);
  return dates(locales, { month: "short", day: "numeric" }).format(at);
}
