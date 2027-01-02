import type { HistoryDay, WeatherView } from "../../ipc/bindings";
import type { OnlineCore, Reading } from "./core";
import { agenda, at } from "./fixtures/agenda";
import { BUILD_NOW, passing, repo } from "./fixtures/builds";
import deploys from "./fixtures/deploys.json";
import { BLOGS, FEEDS_NOW, PAPERS, blogs, following, news, saved } from "./fixtures/feeds";
import { forecast } from "./fixtures/forecast";
import fixture from "./fixtures/github.json";
import type { DeploysCore } from "./deploys";
import type { FeedStories } from "./feeds";
import type { GithubCore } from "./github";
import { OBS_NOW, status } from "./fixtures/obs";
import { PLACES_NOW, line } from "./fixtures/places";
import rates from "./fixtures/rates.json";
import { quietOnlineCore } from "./quiet";

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
/** GitHub's recorded answers (kept for the tests), by the question. */
const github = fixture as unknown as {
  [Asked in "streak" | "pulls" | "repos" | "checks" | "branches" | "stars"]: Awaited<ReturnType<GithubCore[Asked]>>;
};

/** Vercel's and Netlify's, as the commands send them. */
const made = deploys as unknown as Record<
  "vercel" | "netlify",
  { [Asked in "sites" | "deploys"]: Awaited<ReturnType<DeploysCore[Asked]>> }
>;
const DEPLOYS_MS = deploys.vercel.deploys.updatedMs;

/** A smaller number is a length, such as `longestMs`, and no time on the clock. */
const A_TIME = 1e12;

/** A recorded answer as if it were read just now, and never due again. */
function fresh<T>(answer: T, readMs: number = fixture.streak.updatedMs): T {
  const later = Date.now() - readMs;
  const shift = (value: unknown, key: string): unknown => {
    if (Array.isArray(value)) return value.map((item) => shift(item, key));
    if (typeof value === "number") return key === "nextMs" ? Date.now() + DAY : key.endsWith("Ms") && value > A_TIME ? value + later : value;
    if (typeof value !== "object" || value === null) return value;
    return Object.fromEntries(Object.entries(value).map(([name, inner]) => [name, shift(inner, name)]));
  };
  return shift(answer, "") as T;
}

/** The forecast from this hour on. Each hour is the recorded one at the same time of day, so the sun is up by day. */
function weather(): Reading<WeatherView> {
  const now = new Date();
  const hour = Math.floor(now.getTime() / HOUR) * HOUR;
  const byClock = new Map(forecast.hours.map((one) => [new Date(one.timeMs ?? 0).getHours(), one]));
  const value = {
    ...forecast,
    hours: forecast.hours.map((from, at) => {
      const timeMs = hour + at * HOUR;
      return { ...(byClock.get(new Date(timeMs).getHours()) ?? from), timeMs };
    }),
    blocks: forecast.blocks.map((from, at) => ({
      ...from,
      timeMs: new Date(now.getFullYear(), now.getMonth(), now.getDate() + 2, at * 6).getTime(),
    })),
  };
  return { value, updatedMs: now.getTime(), health: "good", nextMs: now.getTime() + DAY };
}

/** When the recorded day's call is, and how far today's events can move without leaving the day. */
const CALL_HOUR = 21;
const FIRST_HOUR = 2;
const LAST_HOUR = 22;

/** The recorded week, from today on. Today's events lie around now: the call is on, whatever the time. */
function week(): typeof agenda {
  const now = Date.now();
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  const shifted = fresh(agenda, now - (midnight - at(0, 0)));
  const later = (Math.min(LAST_HOUR, Math.max(FIRST_HOUR, new Date(now).getHours())) - CALL_HOUR) * HOUR;
  return {
    ...shifted,
    updatedMs: now,
    events: shifted.events.map((event) =>
      (event.startMs ?? 0) < midnight + DAY
        ? { ...event, startMs: (event.startMs ?? 0) + later, endMs: (event.endMs ?? 0) + later }
        : event,
    ),
  };
}

/** On this day, without claiming that anything happened today. */
const history: HistoryDay = {
  month: new Date().getMonth() + 1,
  day: new Date().getDate(),
  events: [
    [1969, "Something that happened on this date, in a line or two."],
    [1903, "Another one, from longer ago. Press it to read its article."],
    [1848, "Each one comes from Wikipedia's page of the day."],
    [1610, "Something from long before that."],
  ].map(([year, text]) => ({ year: Number(year), text: String(text), link: "https://en.wikipedia.org/" })),
};

/** Stories as old now as they were when they were written down. */
function stories(from: Reading<FeedStories>): Reading<FeedStories> {
  const later = Date.now() - FEEDS_NOW;
  const { feeds, stories: all } = from.value ?? { feeds: [], stories: [] };
  const value = { feeds, stories: all.map((story) => ({ ...story, at: story.at === null ? null : story.at + later })) };
  return { value, health: "good", updatedMs: Date.now(), nextMs: Date.now() + DAY };
}

/** The last minutes of answers, up to now. */
function pings(): typeof line {
  const later = Date.now() - PLACES_NOW;
  const { samples, network } = line.value ?? { samples: [], network: null };
  const value = { network, samples: samples.map(({ at: when, ms }) => ({ at: (when ?? 0) + later, ms })) };
  return { value, health: "good", updatedMs: Date.now(), nextMs: Date.now() + DAY };
}

const papers = following(PAPERS, 0);

/**
 * What the library's previews show (src/library/sample.ts): made-up
 * accounts, so browsing it goes nowhere online. A widget that starts with a
 * choice of the user's has made one (`picked`).
 */
export const sampleOnlineCore: OnlineCore = {
  ...quietOnlineCore,
  github: {
    ...quietOnlineCore.github,
    account: () => Promise.resolve({ state: "in" }),
    streak: () => Promise.resolve(fresh(github.streak)),
    pulls: () => Promise.resolve(fresh(github.pulls)),
    repos: () => Promise.resolve(fresh(github.repos)),
    checks: (fullName) =>
      Promise.resolve(
        fullName === repo.fullName
          ? fresh({ value: passing, health: "good", updatedMs: BUILD_NOW, nextMs: 0 } as const, BUILD_NOW)
          : fresh(github.checks),
      ),
    branches: () => Promise.resolve(fresh(github.branches)),
    stars: () => Promise.resolve(fresh(github.stars)),
  },
  obs: {
    ...quietOnlineCore.obs,
    account: () => Promise.resolve({ state: "in" }),
    status: () => Promise.resolve(fresh({ value: status, updatedMs: OBS_NOW, health: "good", nextMs: 0 } as const, OBS_NOW)),
  },
  meetings: { ...quietOnlineCore.meetings, read: () => Promise.resolve(week()) },
  // Dated as they are: rates keep their day.
  money: {
    ...quietOnlineCore.money,
    rates: () => Promise.resolve({ ...rates, health: "good", updatedMs: Date.now(), nextMs: Date.now() + DAY }),
  },
  history: { ...quietOnlineCore.history, day: () => Promise.resolve({ value: history, health: "good", updatedMs: Date.now(), nextMs: Date.now() + DAY }) },
  vercel: {
    ...quietOnlineCore.vercel,
    account: () => Promise.resolve({ state: "in" }),
    // The recorded one is of a try without a network.
    sites: () =>
      Promise.resolve(
        fresh({ ...made.vercel.deploys, value: [{ id: "prj_site", name: "fieldnote-site", team: null }] }, DEPLOYS_MS),
      ),
    deploys: () => Promise.resolve(fresh(made.vercel.deploys, DEPLOYS_MS)),
  },
  netlify: {
    ...quietOnlineCore.netlify,
    account: () => Promise.resolve({ state: "in" }),
    sites: () => Promise.resolve(fresh(made.netlify.sites, DEPLOYS_MS)),
    deploys: () => Promise.resolve(fresh(made.netlify.deploys, DEPLOYS_MS)),
  },
  weather: { ...quietOnlineCore.weather, read: () => Promise.resolve(weather()) },
  feeds: {
    ...quietOnlineCore.feeds,
    stories: ([first]) => Promise.resolve(stories(papers.feeds.some((feed) => feed.url === first) ? news : blogs)),
  },
  latency: { ...quietOnlineCore.latency, trend: () => Promise.resolve(pings()) },
  picked: {
    buildStatus: repo,
    headlines: papers,
    rssFeed: following(BLOGS, 0),
    readLater: saved,
    latency: { host: "play.example.com" },
  },
};
