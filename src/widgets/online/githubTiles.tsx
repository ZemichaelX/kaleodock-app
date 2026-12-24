import { useEffect, useState } from "react";
import { Icon } from "../../design/Icon";
import { Fit } from "../../dock/Small";
import { brief } from "../../dock/brief";
import { CHECK_SHORT, loadRepo } from "./builds";
import { useOnline } from "./core";
import { CHECK_WORDS, CheckMark, useChecks } from "./github";
import { GithubLogo } from "./logos";
import { Beside, Figure, labelled, useGithub } from "./tile";
import type { TileProps } from "./tile";
import { plural, told } from "./words";
import { useMinute } from "../useMinute";

const number = (value: number): string => new Intl.NumberFormat().format(value);

export function StreakTile({ core: { github }, frame, now: fixed }: TileProps) {
  const { on, instead } = useGithub(github);
  const reading = useOnline(on ? github.streak : null, github.backOnline);
  const say = told(reading, useMinute(fixed));
  const streak = reading?.value;
  if (!on) return frame(instead);
  const days = plural(streak?.current ?? 0, "day");
  return frame({
    label: labelled(streak ? `GitHub streak, ${number(streak.current)} ${days}` : "GitHub streak", say),
    children: (
      <>
        <GithubLogo size={20} />
        <Figure value={streak && number(streak.current)} unit={days} say={say} />
      </>
    ),
  });
}

export function PullsTile({ core: { github }, frame, now: fixed }: TileProps) {
  const { on, instead } = useGithub(github);
  const reading = useOnline(on ? github.pulls : null, github.backOnline);
  const say = told(reading, useMinute(fixed));
  const pulls = reading?.value;
  if (!on) return frame(instead);
  return frame({
    label: labelled(pulls ? `Pull requests, ${number(pulls.reviewCount)} to review` : "Pull requests", say),
    onPress: () => {
      github.open("https://github.com/pulls/review-requested");
    },
    children: (
      <>
        <GithubLogo size={20} />
        <Figure value={pulls && number(pulls.reviewCount)} unit="to review" say={say} />
      </>
    ),
  });
}

export function ChecksTile({ id, core: { github }, frame, now: fixed }: TileProps) {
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
  const { repo, repos, checks } = useChecks(github, picked, on);
  const say = told(checks ?? repos, useMinute(fixed));
  if (!on) return frame(instead);
  const run = checks?.health === "missing" ? undefined : checks?.value?.runs[0];
  return frame({
    label: labelled(run && repo ? `${repo.name}, ${repo.branch}: ${CHECK_WORDS[run.check]}` : "GitHub CI", say),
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
            <Fit className="kd-on-dock-word" figure={CHECK_WORDS[run.check]} short={[CHECK_SHORT[run.check]]} />
            <Beside say={say} />
          </>
        )}
        {!run && <Figure say={say} />}
      </>
    ),
  });
}

export function StarsTile({ core: { github }, frame, now: fixed }: TileProps) {
  const { on, instead } = useGithub(github);
  const reading = useOnline(on ? github.stars : null, github.backOnline);
  const say = told(reading, useMinute(fixed));
  const first = reading?.value?.repos[0];
  if (!on) return frame(instead);
  return frame({
    label: labelled(first ? `${first.name}, ${number(first.count)} ${plural(first.count, "star")}` : "GitHub stars", say),
    children: (
      <>
        <Icon name="star" size={20} />
        <Figure value={first && number(first.count)} short={first && brief(first.count, [])} say={say} />
      </>
    ),
  });
}
