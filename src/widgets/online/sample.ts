import type { OnlineCore } from "./core";
import fixture from "./fixtures/github.json";
import type { GithubCore } from "./github";
import { OBS_NOW, status } from "./fixtures/obs";
import { quietOnlineCore } from "./quiet";

const DAY = 86_400_000;
/** GitHub's recorded answers (kept for the tests), by the question. */
const github = fixture as unknown as {
  [Asked in "streak" | "pulls" | "repos" | "checks" | "stars"]: Awaited<ReturnType<GithubCore[Asked]>>;
};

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
    stars: () => Promise.resolve(fresh(github.stars)),
  },
  obs: {
    ...quietOnlineCore.obs,
    account: () => Promise.resolve({ state: "in" }),
    status: () => Promise.resolve(fresh({ value: status, updatedMs: OBS_NOW, health: "good", nextMs: 0 } as const, OBS_NOW)),
  },
};
