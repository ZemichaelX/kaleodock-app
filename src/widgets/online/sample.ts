import type { WeatherView } from "../../ipc/bindings";
import type { OnlineCore } from "./core";
import { agenda, at } from "./fixtures/agenda";
import deploys from "./fixtures/deploys.json";
import { forecast } from "./fixtures/forecast";
import fixture from "./fixtures/github.json";
import type { DeploysCore } from "./deploys";
import type { GithubCore } from "./github";
import { OBS_NOW, status } from "./fixtures/obs";
import { PLACES_NOW, history } from "./fixtures/places";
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

/** A recorded answer as if it were read just now, and never due again. */
function fresh<T>(answer: T, readMs: number = fixture.streak.updatedMs): T {
  const later = Date.now() - readMs;
  const shift = (value: unknown, key: string): unknown => {
    if (Array.isArray(value)) return value.map((item) => shift(item, key));
    if (typeof value === "number") return key === "nextMs" ? Date.now() + DAY : key.endsWith("Ms") ? value + later : value;
    if (typeof value !== "object" || value === null) return value;
    return Object.fromEntries(Object.entries(value).map(([name, inner]) => [name, shift(inner, name)]));
  };
  return shift(answer, "") as T;
}

/** The forecast from this hour on: its days begin at this PC's midnight. */
function weather(): WeatherView {
  const now = new Date();
  const hour = Math.floor(now.getTime() / HOUR) * HOUR;
  return {
    ...forecast,
    updatedMs: now.getTime(),
    hours: forecast.hours.map((from, at) => ({ ...from, timeMs: hour + at * HOUR })),
    blocks: forecast.blocks.map((from, at) => ({
      ...from,
      timeMs: new Date(now.getFullYear(), now.getMonth(), now.getDate() + 2, at * 6).getTime(),
    })),
  };
}

/** The recorded week, from today on. */
function week(): typeof agenda {
  const now = Date.now();
  return fresh(agenda, now - (new Date(now).setHours(0, 0, 0, 0) - at(0, 0)));
}

/**
 * What the library's previews show (src/library/sample.ts): made-up
 * accounts, so browsing it goes nowhere online. A widget that starts with a
 * choice of the user's shows that choice.
 */
export const sampleOnlineCore: OnlineCore = {
  ...quietOnlineCore,
  github: {
    ...quietOnlineCore.github,
    account: () => Promise.resolve({ state: "in" }),
    streak: () => Promise.resolve(fresh(github.streak)),
    pulls: () => Promise.resolve(fresh(github.pulls)),
    repos: () => Promise.resolve(fresh(github.repos)),
    checks: () => Promise.resolve(fresh(github.checks)),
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
  history: { ...quietOnlineCore.history, day: () => Promise.resolve(fresh(history, PLACES_NOW)) },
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
};
