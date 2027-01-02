import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Account } from "./Connect";
import type { Reading } from "./core";
import { left, live, settled, shortAge, since } from "./deploys";
import type { Deploy, DeploysCore, KeyAccount, Site } from "./deploys";
import recorded from "./fixtures/deploys.json";
import { load, save } from "./keep";
import { quietOnlineCore } from "./quiet";
import { OnlineFace } from "./registry";
import { OnlineTile } from "./tiles";
import { age } from "./words";

const ID = 7;
const NOW = recorded.vercel.deploys.updatedMs;
const HOUR = 3_600_000;
const calendar = { locale: "en-GB", hour12: false } as CalendarView;
const SIZES: WidgetSize[] = ["S", "M", "L"];
const vercelDeploys = recorded.vercel.deploys.value as Deploy[];
const netlifyDeploys = recorded.netlify.deploys.value as Deploy[];

type Service = "vercel" | "netlify";
const SITES: Record<Service, Site[]> = {
  vercel: [
    { id: "prj_site", name: "fieldnote-site", team: "team_fieldnote" },
    { id: "prj_docs", name: "fieldnote-docs", team: null },
  ],
  netlify: recorded.netlify.sites.value,
};

function reading<T>(value: T | null, health: Reading<T>["health"] = "good", updatedMs = NOW): Reading<T> {
  return { value, health, updatedMs: value === null ? 0 : updatedMs, nextMs: NOW + HOUR };
}

function fake({
  deploys,
  sites,
  account = { state: "in" },
}: { deploys?: Reading<Deploy[]>; sites?: Reading<Site[]>; account?: KeyAccount } = {}) {
  let tell: (account: KeyAccount) => void = () => undefined;
  const of = (service: Service, own: Deploy[]) => ({
    account: () => Promise.resolve(account),
    onAccount: (listener: (account: Account & KeyAccount) => void) => {
      tell = listener;
      return Promise.resolve(() => undefined);
    },
    disconnect: vi.fn(),
    open: vi.fn<(url: string) => void>(),
    backOnline: () => Promise.resolve(),
    sites: vi.fn(() => Promise.resolve(sites ?? reading(SITES[service]))),
    deploys: vi.fn<DeploysCore["deploys"]>(() => Promise.resolve(deploys ?? reading(own))),
  });
  const core = {
    ...quietOnlineCore,
    takeKeyboard: vi.fn(),
    vercel: { ...of("vercel", vercelDeploys), connect: vi.fn<(token: string) => void>(), openPage: vi.fn() },
    netlify: { ...of("netlify", netlifyDeploys), connect: vi.fn(), openCode: vi.fn() },
  };
  return {
    core,
    tell: async (next: KeyAccount) => {
      await act(async () => {
        tell(next);
        await Promise.resolve();
      });
      await act(() => Promise.resolve());
    },
  };
}

async function show(service: Service, size: WidgetSize | "Dock", { core } = fake()) {
  const kind = `${service}Deploys` as const;
  await act(async () => {
    render(
      size === "Dock" ? (
        <OnlineTile
          id={ID}
          kind={kind}
          calendar={calendar}
          core={core}
          now={NOW}
          frame={({ label, onPress, children }) => (
            <button aria-label={label} onClick={onPress}>
              {children}
            </button>
          )}
        />
      ) : (
        <OnlineFace id={ID} kind={kind} size={size} calendar={calendar} core={core} now={NOW} />
      ),
    );
    await Promise.resolve();
  });
  await act(() => Promise.resolve());
  await act(() => Promise.resolve());
  return core;
}

const press = async (name: string | RegExp, role = "button") => {
  await act(async () => {
    fireEvent.click(screen.getByRole(role, { name }));
    await Promise.resolve();
  });
  await act(() => Promise.resolve());
};
const text = () => document.body.textContent;

beforeEach(() => {
  window.localStorage.clear();
});
afterEach(cleanup);

describe("Vercel deploys", () => {
  it.each([...SIZES, "Dock"] as const)("asks for a token at %s, and reads nothing", async (size) => {
    const core = await show("vercel", size, fake({ account: { state: "out", failure: null } }));
    expect(text()).toContain("Add token");
    expect(core.vercel.sites).not.toHaveBeenCalled();
    expect(core.vercel.deploys).not.toHaveBeenCalled();
  });

  it.each(SIZES)("takes a token at %s, and says when Vercel doesn't know it", async (size) => {
    const faked = fake({ account: { state: "out", failure: null } });
    const core = await show("vercel", size, faked);
    await press("Add token");
    expect(core.takeKeyboard).toHaveBeenCalled();
    const field = screen.getByLabelText<HTMLInputElement>("Vercel token");
    expect(field.type).toBe("password");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Connect" }).disabled).toBe(true);
    await press("Make a token");
    expect(core.vercel.openPage).toHaveBeenCalledOnce();

    fireEvent.change(field, { target: { value: "  made-up " } });
    await press("Connect");
    expect(core.vercel.connect).toHaveBeenCalledWith("made-up");
    await faked.tell({ state: "asking" });
    expect(text()).toContain("Connecting");
    await faked.tell({ state: "out", failure: "key" });
    expect(text()).toContain(size === "S" ? "Not a Vercel token." : "Vercel doesn't know that token.");
    fireEvent.change(field, { target: { value: "another" } });
    expect(text()).not.toMatch(/doesn't know|Not a Vercel/);

    await faked.tell({ state: "in" });
    expect(text()).toContain("fieldnote-site");
    expect(Object.values(window.localStorage).join()).not.toContain("made-up");
  });

  it("doesn't bring its form back when another widget disconnects", async () => {
    const faked = fake({ account: { state: "out", failure: null } });
    const core = await show("vercel", "M", faked);
    await press("Add token");
    await faked.tell({ state: "in" });
    await faked.tell({ state: "out", failure: null });
    expect(screen.queryByLabelText("Vercel token")).toBeNull();
    expect(screen.getByRole("button", { name: "Add token" })).toBeTruthy();
    // The user may be typing in another app by now.
    expect(core.takeKeyboard).toHaveBeenCalledTimes(1);
  });

  it("stops a try with Back", async () => {
    const faked = fake({ account: { state: "out", failure: null } });
    const core = await show("vercel", "M", faked);
    await press("Add token");
    await faked.tell({ state: "asking" });
    await press("Back");
    expect(core.vercel.disconnect).toHaveBeenCalledOnce();
  });

  it("asks for a new token when the old one ended", async () => {
    await show("vercel", "M", fake({ account: { state: "ended" } }));
    expect(text()).toContain("Vercel no longer takes your token. Add a new one.");
  });

  it("shows the project changed last, its production deploy first", async () => {
    const core = await show("vercel", "M");
    expect(core.vercel.deploys).toHaveBeenCalledWith(SITES.vercel[0]);
    const rows = screen.getAllByRole("button").map((row) => row.getAttribute("aria-label"));
    expect(rows.slice(1)).toEqual([
      "main, Tighten result card gaps, Ready, 2 min",
      "feat/saved-searches, Add saved searches, Building, now",
    ]);
    expect(text()).toContain("1 building");
    expect(text()).toContain("3 more: fix/mobile-nav,1h");
  });

  it("opens the page and the logs of the latest one at L", async () => {
    const core = await show("vercel", "L");
    expect(text()).toContain("main, 41s build, by mara-builds");
    await press("Visit");
    await press("Logs");
    expect(core.vercel.open.mock.calls).toEqual([
      ["https://fieldnote-site-k2x9.vercel.app"],
      ["https://vercel.com/fieldnote/fieldnote-site/k2x9"],
    ]);
    // One without a page opens its logs.
    await press(/^feat\/export/);
    expect(core.vercel.open).toHaveBeenLastCalledWith("https://vercel.com/fieldnote/fieldnote-site/e8r5");
  });

  it("keeps the project picked, in the dock too", async () => {
    await show("vercel", "S");
    await press(/Choose another project/);
    await press("fieldnote-docs", "option");
    expect(load(ID, (value): value is Site => value !== null)).toEqual(SITES.vercel[1]);
    cleanup();
    const core = await show("vercel", "Dock");
    expect(core.vercel.sites).not.toHaveBeenCalled();
    expect(core.vercel.deploys).toHaveBeenCalledWith(SITES.vercel[1]);
    expect(screen.getByRole("button").getAttribute("aria-label")).toBe("Vercel deploys, fieldnote-docs, Ready");
  });

  it("draws an upload that has no branch, message or name", async () => {
    const plain = vercelDeploys.map((deploy) => ({ ...deploy, branch: null, title: null, by: null }));
    await show("vercel", "L", fake({ deploys: reading(plain) }));
    expect(text()).toContain("No commit message");
    expect(text()).not.toContain("null");
  });
});

describe("Netlify deploys", () => {
  it.each([...SIZES, "Dock"] as const)("connects in the browser at %s", async (size) => {
    const faked = fake({ account: { state: "out", failure: null } });
    const core = await show("netlify", size, faked);
    await press(/^Connect/);
    expect(core.netlify.connect).toHaveBeenCalledOnce();
    await faked.tell({ state: "browser" });
    await press(size === "S" ? "Open page" : size === "Dock" ? /Say yes/ : "Open the page again");
    expect(core.netlify.openCode).toHaveBeenCalledOnce();
    if (size !== "Dock") {
      await press("Stop connecting Netlify");
      expect(core.netlify.disconnect).toHaveBeenCalledOnce();
    }
    await faked.tell({ state: "in" });
    expect(core.netlify.deploys).toHaveBeenCalledWith(SITES.netlify[0]);
  });

  it.each([
    ["expired", "The sign-in ran out of time. Try again."],
    ["notKept", "Windows did not keep the sign-in. Try again."],
    ["key", "Netlify did not finish the sign-in."],
    ["notSetUp", "Netlify sign-in is not set up in this build."],
  ] as const)("says why it didn't connect: %s", async (failure, words) => {
    await show("netlify", "M", fake({ account: { state: "out", failure } }));
    expect(text()).toContain(words);
  });

  it("shows how far the latest one is, and what is live", async () => {
    await show("netlify", "L");
    expect(text()).toContain("main, started 1 min ago, about 2 min left");
    expect(screen.getByRole("img").getAttribute("aria-label")).toBe("Step 2 of 4: Build");
    expect(text()).toMatch(/Live since \d\d:\d\d: Fix nav contrast/);
  });

  it("reads each deploy as a phrase, with how it went once", async () => {
    const [first, ...others] = netlifyDeploys;
    const deploys = [first, ...others.map((one, at) => (at === 0 ? { ...one, stage: "failed" as const, liveMs: null } : one))].filter((one) => one !== undefined);
    const names = () => screen.getAllByRole("button").map((button) => button.getAttribute("aria-label")).slice(1);
    await show("netlify", "M", fake({ deploys: reading(deploys) }));
    expect(names()).toEqual(["Add guide pages. Started 1 min ago, about 3 min left. Open it"]);
    cleanup();
    await show("netlify", "L", fake({ deploys: reading(deploys) }));
    expect(names()).toEqual([
      "Add guide pages. main, started 1 min ago, about 3 min left. Open it",
      "Fix nav contrast, Failed, 4 min ago",
      "Pricing copy, 2h ago, Ready",
      "New screenshots, Failed, 24h ago",
    ]);
  });

  it("says what the site shows at S and in the dock, while a new one is built", async () => {
    await show("netlify", "S");
    expect(text()).toContain("PublishedFix nav contrast");
    expect(text()).toContain("Building");
    cleanup();
    await show("netlify", "Dock");
    expect(screen.getByRole("button").getAttribute("aria-label")).toBe(
      "Netlify deploys, fieldnote-docs, Published, Building a new one",
    );
  });

  it("draws no steps for one that failed", async () => {
    const [, ...ended] = netlifyDeploys;
    const deploys = ended.map((one, at) => (at === 0 ? { ...one, stage: "failed" as const, liveMs: null, url: null } : one));
    await show("netlify", "M", fake({ deploys: reading(deploys) }));
    expect(text()).toContain("Failed 4 min ago");
    expect(screen.queryByRole("img")).toBeNull();
    expect(text()).toContain("Pricing copy");
  });
});

describe.each(["vercel", "netlify"] as const)("%s, when a reading didn't come", (service) => {
  const own = service === "vercel" ? vercelDeploys : netlifyDeploys;

  it.each(SIZES)("keeps the old one at %s and says how old", async (size) => {
    await show(service, size, fake({ deploys: reading(own, "offline", NOW - 2 * HOUR) }));
    expect(text()).toContain("No answer, 2h old");
  });

  it.each(SIZES)("says why there is none at %s", async (size) => {
    await show(service, size, fake({ deploys: reading<Deploy[]>(null, "limited") }));
    expect(text()).toContain("asked us to slow down");
    cleanup();
    await show(service, size, fake({ sites: reading<Site[]>(null, "offline") }));
    expect(text()).toContain("Can’t reach");
    cleanup();
    await show(service, size, fake({ sites: reading<Site[]>([]) }));
    expect(text()).toMatch(/No (project|site)s in this account yet/);
    cleanup();
    await show(service, size, fake({ deploys: reading<Deploy[]>([]) }));
    expect(text()).toContain("No deploys yet.");
  });

  it("lets another be picked when it is gone", async () => {
    save(ID, { id: "old", name: "fieldnote-old", team: null });
    await show(service, "M", fake({ deploys: reading(own, "missing") }));
    expect(text()).toContain("fieldnote-old is gone");
    await press(/Choose another/);
    expect(screen.getAllByRole("option")).toHaveLength(2);
  });
});

describe("words", () => {
  const deploy = netlifyDeploys.find((one) => one.stage === "building");
  if (!deploy) throw new Error("the fixture has one building");

  it("takes the last one's time to say how long is left", () => {
    expect(left(deploy, netlifyDeploys, NOW)).toBe("about 2 min left");
    expect(left(deploy, netlifyDeploys.map((one) => (one === deploy ? one : { ...one, seconds: 76 * 60 })), NOW)).toBe("about 1h 15m left");
    expect(left(deploy, netlifyDeploys, NOW + HOUR)).toBeNull();
    expect(left(deploy, [deploy], NOW)).toBeNull();
  });

  it("writes an age as every other length: 45 min, 3h, 3d (KD-277)", () => {
    expect([0.75 * HOUR, 3 * HOUR, 73 * HOUR].map((ms) => age(ms))).toEqual(["45 min", "3h", "3d"]);
  });

  it("goes by the site's own deploys, not previews", () => {
    const preview = { ...deploy, id: "p", production: false, stage: "failed" } as Deploy;
    expect(settled([preview, ...netlifyDeploys])?.title).toBe("Fix nav contrast");
    expect(settled([preview])).toBe(preview);
    expect(live(netlifyDeploys)?.title).toBe("Fix nav contrast");
  });

  it("writes ages short, and days by their name", () => {
    expect([0, 59, 90, 3 * 60, 47 * 60, 49 * 60].map((minutes) => shortAge(NOW - minutes * 60_000, NOW))).toEqual([
      "now",
      "59 min",
      "1h",
      "3h",
      "47h",
      "2d",
    ]);
    const at = new Date(2026, 11, 22, 21, 27).getTime();
    const time = () => "21:23";
    expect(since(at - 240_000, at, time, "en-GB")).toBe("21:23");
    expect(since(at - 24 * HOUR, at, time, "en-GB")).toBe("Monday");
    expect(since(at - 20 * 24 * HOUR, at, time, "en-GB")).toBe("2 December");
  });
});
