// What the four GitHub widgets share: their shapes as the core sends them
// (crates/core/src/online/github_views.rs), the account in front of them,
// and a check's mark.
import type { ReactNode } from "react";
import { useCallback, useState } from "react";
import { Icon } from "../../design/Icon";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { Connect, Connected } from "./Connect";
import type { ConnectWords, ServiceLook } from "./Connect";
import { useAccount } from "./core";
import type { OnlineCore } from "./core";
import { GithubLogo } from "./logos";

export type CheckState = "none" | "running" | "passed" | "failed" | "stopped";

export interface Streak {
  login: string;
  current: number;
  best: number;
  commits: number;
  /** Oldest first, from a Sunday; the last is today. */
  days: { date: string; count: number; level: number }[];
}

export interface Pull {
  number: number;
  title: string;
  repo: string;
  url: string;
  draft: boolean;
  comments: number;
  check: CheckState;
}

export interface Pulls {
  reviewCount: number;
  review: Pull[];
  mineCount: number;
  mine: Pull[];
  drafts: number;
}

export interface Repo {
  name: string;
  fullName: string;
  branch: string;
}

export interface Run {
  number: number;
  title: string;
  url: string;
  check: CheckState;
  startedMs: number;
  seconds: number | null;
}

export interface Checks {
  runs: Run[];
  steps: { name: string; check: CheckState; seconds: number | null }[];
}

export interface Curve {
  days: number;
  new: number;
  points: number[];
}

export interface Stars {
  repos: { name: string; fullName: string; count: number; week: number }[];
  month: Curve | null;
  year: Curve | null;
}

export const GITHUB: ServiceLook = {
  service: "github",
  name: "GitHub",
  logo: (size) => <GithubLogo size={size} />,
};

export interface GithubWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: OnlineCore;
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
  core: OnlineCore;
  size: WidgetSize;
  words: ConnectWords;
  children: (openAccount: () => void) => ReactNode;
}) {
  const account = useAccount(core, "github");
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

export const CHECK_WORDS: Record<CheckState, string> = {
  none: "No checks",
  running: "Running",
  passed: "Passing",
  failed: "Failing",
  stopped: "Stopped",
};

/** A check's mark at 16 (or 22, CI's S): a tick, a cross, the ring while it runs. */
export function CheckMark({ check, size = 16, label }: { check: CheckState; size?: 16 | 22; label?: boolean }) {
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

function CheckIcon({ check, size }: { check: CheckState; size: 16 | 22 }) {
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
export function checkTone(check: CheckState): "up" | "down" | "warn" | undefined {
  if (check === "passed") return "up";
  if (check === "failed") return "down";
  return check === "running" ? "warn" : undefined;
}
