import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { WidgetKind } from "../../ipc/bindings";
import { ask, open, useAccount, useOnline } from "./core";
import type { OnlineCore } from "./core";
import { CHECK_WORDS, CheckMark } from "./github";
import type { Pulls, Stars, Streak } from "./github";
import { loadRepo, useChecks } from "./GithubChecks";
import { PULLS } from "./GithubPulls";
import { STARS } from "./GithubStars";
import { STREAK, plural } from "./GithubStreak";
import { GithubLogo } from "./logos";
import "./online.css";

/** A dock tile's hook: what it shows and what Narrator reads. */
export type OnlineTile = (props: { id: number; core: OnlineCore; now?: number | undefined }) => {
  label: string;
  face: ReactNode;
  press?: () => void;
};

function Figure({ value, unit }: { value: string; unit?: string }) {
  return (
    <>
      <span className="dock-w-figure">{value}</span>
      {unit && <span className="dock-w-label">{unit}</span>}
    </>
  );
}

const number = (value: number): string => new Intl.NumberFormat().format(value);

/**
 * The account in front of a tile. Not signed in, the tile offers to
 * connect: a press starts it, and the code waits on the desktop widget.
 */
function useGithub(core: OnlineCore): { on: boolean; instead: ReturnType<OnlineTile> } {
  const account = useAccount(core, "github");
  const waiting = account?.state === "code" ? account.code : null;
  return {
    on: account?.state === "in",
    instead: {
      label: waiting ? `Type ${waiting} on GitHub's page in your browser` : "Connect GitHub",
      face: (
        <>
          <GithubLogo size={20} />
          <span className="dock-w-label">{account === null ? "" : (waiting ?? "Connect")}</span>
        </>
      ),
      press: () => {
        void ask(core, waiting ? "openCode" : "connect", { service: "github" });
      },
    },
  };
}

const useStreakTile: OnlineTile = ({ core }) => {
  const { on, instead } = useGithub(core);
  const streak = useOnline<Streak>(core, on ? STREAK : null)?.value;
  if (!on) return instead;
  return {
    label: streak ? `GitHub streak, ${number(streak.current)} ${plural(streak.current, "day")}` : "GitHub streak",
    face: (
      <>
        <GithubLogo size={20} />
        {streak && <Figure value={number(streak.current)} unit={plural(streak.current, "day")} />}
      </>
    ),
  };
};

const usePullsTile: OnlineTile = ({ core }) => {
  const { on, instead } = useGithub(core);
  const pulls = useOnline<Pulls>(core, on ? PULLS : null)?.value;
  if (!on) return instead;
  return {
    label: pulls ? `Pull requests, ${number(pulls.reviewCount)} to review` : "Pull requests",
    face: (
      <>
        <GithubLogo size={20} />
        {pulls && <Figure value={number(pulls.reviewCount)} unit="to review" />}
      </>
    ),
    press: () => {
      open(core, "https://github.com/pulls/review-requested");
    },
  };
};

const useChecksTile: OnlineTile = ({ id, core }) => {
  const { on, instead } = useGithub(core);
  // The repository is picked on the desktop widget, in another window.
  const [picked, setPicked] = useState(() => loadRepo(id));
  useEffect(() => {
    const again = () => {
      setPicked(loadRepo(id));
    };
    window.addEventListener("storage", again);
    return () => {
      window.removeEventListener("storage", again);
    };
  }, [id]);
  const { repo, checks } = useChecks(core, picked, on);
  if (!on) return instead;
  const run = checks?.value?.runs[0];
  return {
    label: run && repo ? `${repo.name}, ${repo.branch}: ${CHECK_WORDS[run.check]}` : "GitHub CI",
    face: (
      <>
        <GithubLogo size={20} />
        {run && (
          <>
            <CheckMark check={run.check} label={false} />
            <span className="dock-w-figure kd-on-dock-word">{CHECK_WORDS[run.check]}</span>
          </>
        )}
      </>
    ),
    ...(run
      ? {
          press: () => {
            open(core, run.url);
          },
        }
      : {}),
  };
};

const useStarsTile: OnlineTile = ({ core }) => {
  const { on, instead } = useGithub(core);
  const first = useOnline<Stars>(core, on ? STARS : null)?.value?.repos[0];
  if (!on) return instead;
  return {
    label: first ? `${first.name}, ${number(first.count)} ${plural(first.count, "star")}` : "GitHub stars",
    face: (
      <>
        <Icon name="star" size={20} />
        {first && <Figure value={number(first.count)} />}
      </>
    ),
  };
};

/** The dock tile of an online widget, or null for a kind without one. */
export function onlineTile(kind: WidgetKind): OnlineTile | null {
  switch (kind) {
    case "githubStreak":
      return useStreakTile;
    case "githubPulls":
      return usePullsTile;
    case "githubChecks":
      return useChecksTile;
    case "githubStars":
      return useStarsTile;
    default:
      return null;
  }
}
