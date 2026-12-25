// What Vercel deploys and Netlify deploys share: the project each follows,
// its deploys, and the words for them (src-tauri/src/online/deploys.rs).
import { useMemo } from "react";
import type {
  DeploySite_Serialize as Site,
  DeployStage,
  KeyAccount_Serialize as KeyAccount,
  SiteDeploy_Serialize as Deploy,
} from "../../ipc/bindings";
import { midnight } from "./agendaDays";
import type { AccountCore } from "./Connect";
import { useOnline } from "./core";
import type { Reading } from "./core";
import { useKept } from "./keep";
import { dates } from "../../zone/dates";
import { lengthText } from "../../island/length";

export type { Deploy, KeyAccount, Site };

export interface DeploysCore {
  /** Opens a deploy's page, or its logs, in the browser. */
  open: (url: string) => void;
  backOnline: () => Promise<unknown>;
  /** The projects, the last changed first. */
  sites: () => Promise<Reading<Site[]>>;
  /** A project's latest deploys, newest first. */
  deploys: (site: Site) => Promise<Reading<Deploy[]>>;
}

/** An account by a token the user makes and pastes. */
export interface TokenCore {
  account: () => Promise<KeyAccount>;
  onAccount: (listener: (account: KeyAccount) => void) => Promise<() => void>;
  /** The token goes to the core once and never comes back. */
  connect: (token: string) => void;
  /** The service's page where tokens are made. */
  openPage: () => void;
  disconnect: () => void;
}

export type VercelCore = DeploysCore & TokenCore;
export type NetlifyCore = AccountCore & DeploysCore;

const isSite = (value: unknown): value is Site | null => {
  const site = value as Partial<Site> | null;
  return typeof site?.id === "string" && typeof site.name === "string" && (site.team === null || typeof site.team === "string");
};

/** The project a widget follows (the last changed one until the user picks) and its deploys. */
export function useDeploys(id: number, core: DeploysCore, on: boolean) {
  const [kept, change] = useKept<Site | null>(id, isSite, null);
  const sites = useOnline(on && !kept ? core.sites : null, core.backOnline);
  const site = kept ?? sites?.value?.[0] ?? null;
  // The same project is a new object at each reading of the list.
  const text = on && site ? JSON.stringify(site) : null;
  const read = useMemo(() => (text === null ? null : () => core.deploys(JSON.parse(text) as Site)), [core, text]);
  const reading = useOnline(read, core.backOnline);
  return { site, sites, reading, change };
}

/** Still on its way. */
export const busy = (deploy: Deploy): boolean =>
  deploy.stage === "waiting" || deploy.stage === "building" || deploy.stage === "deploying";

/** The deploy a widget is about: the site's own latest, or any while it has none. */
export const latest = (deploys: readonly Deploy[]): Deploy | undefined => deploys.find((one) => one.production) ?? deploys[0];

/** For S and the dock: how the site stands, by the last of its own deploys that ended. */
export const settled = (deploys: readonly Deploy[]): Deploy | undefined =>
  deploys.find((one) => one.production && (one.stage === "ready" || one.stage === "failed")) ?? latest(deploys);

/** The deploy the site shows now. */
export const live = (deploys: readonly Deploy[]): Deploy | undefined => deploys.find((one) => one.liveMs !== null);

const WORDS: Record<DeployStage, string> = {
  waiting: "Waiting",
  building: "Building",
  deploying: "Deploying",
  ready: "Ready",
  failed: "Failed",
  stopped: "Stopped",
};

export const stageWords = (deploy: Deploy): string => WORDS[deploy.stage];

/** Netlify's own word for one that is on the site. */
export const netlifyWords = (deploy: Deploy): string =>
  deploy.stage === "ready" && deploy.production ? "Published" : WORDS[deploy.stage];

export function stageTone(deploy: Deploy): "up" | "down" | "warn" | undefined {
  if (deploy.stage === "ready") return "up";
  if (deploy.stage === "failed") return "down";
  return busy(deploy) ? "warn" : undefined;
}

/** When it ended, or started while it hasn't. */
export const whenMs = (deploy: Deploy): number => (deploy.startedMs ?? 0) + (busy(deploy) ? 0 : (deploy.seconds ?? 0) * 1000);

const MINUTE = 60_000;

/**
 * How long is left, by how long the site's last one took: "about 2 min
 * left". Null when there is none to go by, or it is late already.
 */
export function left(deploy: Deploy, deploys: readonly Deploy[], now: number): string | null {
  const before = deploys.find((one) => one !== deploy && one.stage === "ready" && one.production === deploy.production && one.seconds !== null);
  if (!busy(deploy) || before?.seconds == null) return null;
  const ms = (deploy.startedMs ?? now) + before.seconds * 1000 - now;
  return ms <= 0 ? null : `about ${String(Math.ceil(ms / MINUTE))} min left`;
}

/** "2 min", "3h", "4d", "now": the age at the end of a row. */
export function shortAge(then: number, now: number): string {
  const minutes = Math.floor((now - then) / MINUTE);
  if (minutes < 1) return "now";
  if (minutes < 60) return lengthText(minutes);
  return minutes < 48 * 60 ? `${String(Math.floor(minutes / 60))}h` : `${String(Math.floor(minutes / 1440))}d`;
}

/** "21:23" today, "Thursday" within a week, "4 December" before. */
export function since(ms: number, now: number, time: (at: Date) => string, locale: string): string {
  if (ms >= midnight(now)) return time(new Date(ms));
  const recent = midnight(now) - ms < 6 * 24 * 60 * MINUTE;
  return dates(locale, recent ? { weekday: "long" } : { day: "numeric", month: "long" }).format(ms);
}
