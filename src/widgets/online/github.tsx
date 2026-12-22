// What the GitHub widgets share: the core they ask
// (src-tauri/src/online/github.rs), the account in front of them, and a
// check's mark.
import type { ReactNode } from "react";
import { useCallback, useMemo, useState } from "react";
import { Icon } from "../../design/Icon";
import type {
  CalendarView,
  GithubCheck,
  GithubChecks_Serialize as GithubChecks,
  GithubPulls,
  GithubRepo,
  GithubStars_Serialize as GithubStars,
  GithubStreak,
  WidgetSize,
} from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { Connect, Connected } from "./Connect";
import type { AccountCore, ConnectWords, ServiceLook } from "./Connect";
import { useOnline } from "./core";
import type { Reading } from "./core";
import { GithubLogo } from "./logos";

/** The GitHub widgets' commands. Every function stays the same one, so hooks can depend on it. */
export interface GithubCore extends AccountCore {
  /** Opens a page on github.com in the browser. */
  open: (url: string) => void;
  backOnline: () => Promise<unknown>;
  streak: () => Promise<Reading<GithubStreak>>;
  pulls: () => Promise<Reading<GithubPulls>>;
  /** The repositories pushed to last. */
  repos: () => Promise<Reading<GithubRepo[]>>;
  /** The runs on a branch of `repo` ("owner/name"). */
  checks: (repo: string, branch: string) => Promise<Reading<GithubChecks>>;
  /** The branches of `repo` that ran lately, the last one first. */
  branches: (repo: string) => Promise<Reading<string[]>>;
  stars: () => Promise<Reading<GithubStars>>;
}

/** The repository a CI widget watches (the last pushed one until the user picks) and its runs. */
export function useChecks(core: GithubCore, picked: GithubRepo | null, on: boolean) {
  const repos = useOnline(on && !picked ? core.repos : null, core.backOnline);
  const repo = picked ?? repos?.value?.[0] ?? null;
  const fullName = on ? repo?.fullName : undefined;
  const branch = repo?.branch ?? "";
  const read = useMemo(() => (fullName === undefined ? null : () => core.checks(fullName, branch)), [core, fullName, branch]);
  const checks = useOnline(read, core.backOnline);
  return { repo, repos, checks };
}

export const GITHUB: ServiceLook = {
  name: "GitHub",
  logo: (size) => <GithubLogo size={size} />,
};

export interface GithubWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: GithubCore;
  /** For tests and the design shots: the time now. */
  now?: number | undefined;
}

/**
 * The account in front of a GitHub widget: its Connect states until it is
 * signed in, then the widget. The widget's heading opens the account card.
 */
export function WithGithub({
  core,
  size,
  words,
  children,
}: {
  core: GithubCore;
  size: WidgetSize;
  words: ConnectWords;
  children: (openAccount: () => void) => ReactNode;
}) {
  const account = useCoreValue(core.account, core.onAccount);
  const [card, setCard] = useState(false);
  const close = useCallback(() => {
    setCard(false);
  }, []);
  // Until the core has said where the account stands: a frame or two.
  if (!account) return null;
  if (account.state !== "in") {
    return <Connect core={core} look={GITHUB} words={words} size={size} account={account} />;
  }
  if (card) return <Connected core={core} look={GITHUB} size={size} onDone={close} />;
  return children(() => {
    setCard(true);
  });
}

export const CHECK_WORDS: Record<GithubCheck, string> = {
  none: "No checks",
  running: "Running",
  passed: "Passing",
  failed: "Failing",
  stopped: "Stopped",
};

/** A check's mark at 16 (or 22, CI's S): a tick, a cross, the ring while it runs. */
export function CheckMark({ check, size = 16, label }: { check: GithubCheck; size?: 16 | 22; label?: boolean }) {
  const words = label === false ? {} : { role: "img", "aria-label": CHECK_WORDS[check] };
  return (
    <span className="kd-on-check" data-check={check} style={{ width: size, height: size }} {...words}>
      {check === "running" ? (
        <svg width={size} height={size} viewBox="0 0 16 16" fill="none" strokeWidth="2">
          <circle className="kd-on-ring-track" cx="8" cy="8" r="6" />
          <path className="kd-on-ring" d="M8 2A6 6 0 1 1 3.5 12" strokeLinecap="round" />
        </svg>
      ) : check === "none" ? (
        <span className="kd-on-check-none" />
      ) : (
        <CheckIcon check={check} size={size} />
      )}
    </span>
  );
}

function CheckIcon({ check, size }: { check: GithubCheck; size: 16 | 22 }) {
  const name = check === "passed" ? "check-circle" : "close-circle";
  // CI's S draws the mark at 22, from the 20 px file.
  return size === 22 ? (
    <span className="kd-on-check-big">
      <Icon name={name} size={20} />
    </span>
  ) : (
    <Icon name={name} size={16} />
  );
}

/** The tone a check gives its chip. */
export function checkTone(check: GithubCheck): "up" | "down" | "warn" | undefined {
  if (check === "passed") return "up";
  if (check === "failed") return "down";
  return check === "running" ? "warn" : undefined;
}
