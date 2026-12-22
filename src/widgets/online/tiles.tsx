import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { CalendarView } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import { loadRepo } from "./ChecksWidget";
import { plural } from "./StreakWidget";
import type { OnlineCore } from "./core";
import { useOnline } from "./core";
import { CHECK_WORDS, CheckMark, useChecks } from "./github";
import type { GithubCore } from "./github";
import { GithubLogo } from "./logos";

/** What a tile in the dock is given: the shell's own frame draws the pill, its menu and its press. */
export type Frame = (tile: { label: string; onPress?: () => void; children: ReactNode }) => ReactNode;

export interface TileProps {
  id: number;
  /** How the user writes times. */
  calendar: Pick<CalendarView, "locale" | "hour12">;
  core: OnlineCore;
  frame: Frame;
  /** For tests and the design shots. */
  now?: number | undefined;
}

export function Figure({ value, unit }: { value: string; unit?: string }) {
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
 * connect: a press starts it, and the tile then shows the code to type.
 */
export function useGithub(core: GithubCore): { on: boolean; instead: Parameters<Frame>[0] } {
  const account = useCoreValue(core.account, core.onAccount);
  const code = account?.state === "code" ? account.code : null;
  return {
    on: account?.state === "in",
    instead: {
      label: code ? `Type ${code} on GitHub's page in your browser` : "Connect GitHub",
      onPress: code ? core.openCode : core.connect,
      children: (
        <>
          <GithubLogo size={20} />
          <span className="dock-w-label">{account === null ? "" : (code ?? "Connect")}</span>
        </>
      ),
    },
  };
}

export function StreakTile({ core: { github }, frame }: TileProps) {
  const { on, instead } = useGithub(github);
  const streak = useOnline(on ? github.streak : null, github.backOnline)?.value;
  if (!on) return frame(instead);
  const days = plural(streak?.current ?? 0, "day");
  return frame({
    label: streak ? `GitHub streak, ${number(streak.current)} ${days}` : "GitHub streak",
    children: (
      <>
        <GithubLogo size={20} />
        {streak && <Figure value={number(streak.current)} unit={days} />}
      </>
    ),
  });
}

export function PullsTile({ core: { github }, frame }: TileProps) {
  const { on, instead } = useGithub(github);
  const pulls = useOnline(on ? github.pulls : null, github.backOnline)?.value;
  if (!on) return frame(instead);
  return frame({
    label: pulls ? `Pull requests, ${number(pulls.reviewCount)} to review` : "Pull requests",
    onPress: () => {
      github.open("https://github.com/pulls/review-requested");
    },
    children: (
      <>
        <GithubLogo size={20} />
        {pulls && <Figure value={number(pulls.reviewCount)} unit="to review" />}
      </>
    ),
  });
}

export function ChecksTile({ id, core: { github }, frame }: TileProps) {
  const { on, instead } = useGithub(github);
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
  const { repo, checks } = useChecks(github, picked, on);
  if (!on) return frame(instead);
  const run = checks?.value?.runs[0];
  return frame({
    label: run && repo ? `${repo.name}, ${repo.branch}: ${CHECK_WORDS[run.check]}` : "GitHub CI",
    ...(run
      ? {
          onPress: () => {
            github.open(run.url);
          },
        }
      : {}),
    children: (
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
  });
}

export function StarsTile({ core: { github }, frame }: TileProps) {
  const { on, instead } = useGithub(github);
  const first = useOnline(on ? github.stars : null, github.backOnline)?.value?.repos[0];
  if (!on) return frame(instead);
  return frame({
    label: first ? `${first.name}, ${number(first.count)} ${plural(first.count, "star")}` : "GitHub stars",
    children: (
      <>
        <Icon name="star" size={20} />
        {first && <Figure value={number(first.count)} />}
      </>
    ),
  });
}
