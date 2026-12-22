import { useCallback, useState } from "react";
import { Icon } from "../../design/Icon";
import { Connected } from "./Connect";
import { open, useOnline } from "./core";
import type { OnlineCore, Reading } from "./core";
import { CHECK_WORDS, CheckMark, GITHUB, WithGithub, checkTone } from "./github";
import type { Checks, GithubWidgetProps, Repo, Run } from "./github";
import { Chip, Head, Quiet } from "./parts";
import { load, save } from "./store";
import { ago, missing, stale, took } from "./words";
import { useMinute } from "../NextEventWidget";

const REPOS = { what: "githubRepos" };

const isRepo = (value: unknown): value is Repo => {
  const repo = value as Partial<Repo> | null;
  return typeof repo?.name === "string" && typeof repo.fullName === "string" && typeof repo.branch === "string";
};

export interface Watched {
  repo: Repo | null;
  /** The list it is picked from; not asked for while one is picked. */
  repos: Reading<Repo[]> | null;
  checks: Reading<Checks> | null;
}

/** The repository this widget watches (the last pushed one until the user picks) and its checks. */
export function useChecks(core: OnlineCore, picked: Repo | null, on: boolean): Watched {
  const repos = useOnline<Repo[]>(core, on && !picked ? REPOS : null);
  const repo = picked ?? repos?.value?.[0] ?? null;
  const checks = useOnline<Checks>(
    core,
    on && repo ? { what: "githubChecks", repo: repo.fullName, branch: repo.branch } as { what: string } : null,
  );
  return { repo, repos, checks };
}

export const loadRepo = (id: number): Repo | null => load(id, isRepo);

/** Picks the repository, from those pushed to last. */
function Picker({ core, picked, onPick }: { core: OnlineCore; picked: Repo | null; onPick: (repo: Repo) => void }) {
  const repos = useOnline<Repo[]>(core, REPOS);
  if (!repos?.value) return <span className="kd-w-label kd-on-wrap">{missing("GitHub", repos)}</span>;
  if (repos.value.length === 0) {
    return <span className="kd-w-label kd-on-wrap">No repositories this sign-in can see.</span>;
  }
  return (
    <div className="kd-on-list" role="listbox" aria-label="Repository">
      {repos.value.map((repo) => (
        <button
          key={repo.fullName}
          type="button"
          role="option"
          aria-selected={repo.fullName === picked?.fullName}
          className="kd-on-pick kd-w-label"
          title={repo.fullName}
          onClick={() => {
            onPick(repo);
          }}
        >
          <span className="kd-on-clip">{repo.name}</span>
          {repo.fullName === picked?.fullName && <Icon name="check" size={16} />}
        </button>
      ))}
    </div>
  );
}

/** One bar per run, oldest first, as tall as the run was long. */
function Bars({ runs, count }: { runs: readonly Run[]; count: number }) {
  const shown = runs.slice(0, count).reverse();
  const longest = Math.max(1, ...shown.map((run) => run.seconds ?? 0));
  return (
    <div className="kd-on-bars" aria-hidden="true">
      {Array.from({ length: count - shown.length }, (_, at) => (
        <span key={`none-${String(at)}`} data-check="empty" style={{ height: 4 }} />
      ))}
      {shown.map((run) => (
        <span
          key={run.number}
          data-check={run.check}
          style={{ height: 10 + Math.round((12 * (run.seconds ?? longest)) / longest) }}
        />
      ))}
    </div>
  );
}

function Face({ id, size, core, now: fixed, openAccount }: GithubWidgetProps & { openAccount: () => void }) {
  const [picked, setPicked] = useState<Repo | null>(() => loadRepo(id));
  const [picking, setPicking] = useState(false);
  const { repo, repos, checks } = useChecks(core, picked, true);
  const now = useMinute(fixed);
  const done = useCallback(() => {
    setPicking(false);
  }, []);

  if (picking) {
    return (
      <Connected core={core} look={GITHUB} size={size} onDone={done}>
        <Picker
          core={core}
          picked={repo}
          onPick={(next) => {
            save(id, next);
            setPicked(next);
            done();
          }}
        />
      </Connected>
    );
  }

  const heading = (label: string, children?: React.ReactNode) => (
    <Head
      mark={GITHUB.logo(16)}
      label={label}
      opens={repo ? "Choose another repository" : "Your GitHub account"}
      onOpen={() => {
        if (repo) setPicking(true);
        else openAccount();
      }}
    >
      {children}
    </Head>
  );
  const label = !repo ? "CI" : size === "S" ? `CI, ${repo.branch}` : size === "M" ? `${repo.name}, ${repo.branch}` : repo.name;
  const read = checks?.value;
  const run = read?.runs[0];
  if (!repo || !read || !run) {
    const words =
      repos?.value && !repo
        ? "No repositories this sign-in can see."
        : read
          ? `Nothing has run on ${repo?.branch ?? "it"} yet`
          : missing("GitHub", repo ? checks : repos);
    return (
      <Quiet size={size} head={heading(label)}>
        {words}
      </Quiet>
    );
  }
  const old = stale(checks, now);
  const when = run.check === "running" ? `started ${ago(run.startedMs, now)}` : ago(run.startedMs + (run.seconds ?? 0) * 1000, now);
  const number = String(run.number);
  const chip = (
    <Chip dot tone={checkTone(run.check)}>
      {CHECK_WORDS[run.check]}
    </Chip>
  );

  if (size === "S") {
    return (
      <div className="kd-on" data-size="S">
        {heading(label)}
        <button
          type="button"
          className="kd-on-run"
          aria-label={`${CHECK_WORDS[run.check]}. Run ${number}, ${when}. Open it on GitHub`}
          onClick={() => {
            open(core, run.url);
          }}
        >
          <span className="kd-on-run-state">
            <CheckMark check={run.check} size={22} label={false} />
            <span className="kd-w-display-s">{CHECK_WORDS[run.check]}</span>
          </span>
          <span className="kd-w-label kd-on-clip">{old ?? `Run ${number}, ${ago(run.startedMs + (run.seconds ?? 0) * 1000, now)}`}</span>
        </button>
        <Bars runs={read.runs} count={10} />
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kd-on" data-size="M" data-gap="12">
        {heading(label, chip)}
        <div className="kd-on-steps">
          {/* What needs a look comes first: failed, then running. */}
          {firstToSee(read.steps, 3).map((step) => (
            <span key={step.name} className="kd-on-step">
              <CheckMark check={step.check} />
              <span className="kd-w-title kd-on-clip">{step.name}</span>
              <span className="kd-w-label">
                {step.check === "running" ? "running" : step.seconds === null ? "waiting" : took(step.seconds)}
              </span>
            </span>
          ))}
        </div>
        <button
          type="button"
          className="kd-on-branch kd-on-last"
          onClick={() => {
            open(core, run.url);
          }}
        >
          <Icon name="branch" size={16} />
          <span className="kd-w-caption kd-on-clip">
            {old ?? `Run ${number} on ${repo.branch}, started ${ago(run.startedMs, now)}`}
          </span>
        </button>
      </div>
    );
  }

  const finished = read.runs.filter((one) => one.check !== "running");
  const passed = finished.filter((one) => one.check === "passed").length;
  const longest = Math.max(1, ...read.steps.map((step) => step.seconds ?? 0));
  return (
    <div className="kd-on" data-size="L">
      {heading(label, chip)}
      <div className="kd-on-stack">
        <button
          type="button"
          className="kd-on-stat kd-on-stat-press"
          onClick={() => {
            open(core, run.url);
          }}
        >
          <span className="kd-w-display-s kd-on-clip">{`Run ${number} on ${repo.branch}`}</span>
          <span className="kd-on-parts kd-w-label">
            <span className="kd-on-clip">{run.title}</span>
            <span>{`, ${run.seconds === null ? "" : `${took(run.seconds)}, `}${when}`}</span>
          </span>
        </button>
        <div className="kd-on-steps" data-gap="8">
          {firstToSee(read.steps, 5).map((step) => (
            <span key={step.name} className="kd-on-step" data-bar="">
              <CheckMark check={step.check} />
              <span className="kd-w-label kd-on-clip kd-on-step-name">{step.name}</span>
              <span className="kd-on-track">
                <span
                  data-check={step.check}
                  style={{ width: `${String(Math.round((65 * (step.seconds ?? 0)) / longest))}%` }}
                />
              </span>
              <span className="kd-w-caption">
                {step.check === "running" ? "running" : step.seconds === null ? "waiting" : took(step.seconds)}
              </span>
            </span>
          ))}
        </div>
        <div className="kd-on-runs">
          <div className="kd-on-foot">
            <span className="kd-w-caption">{`Last ${String(finished.length)} runs`}</span>
            <span className="kd-w-caption">{`${String(passed)} passed`}</span>
          </div>
          <Bars runs={read.runs} count={20} />
        </div>
      </div>
      {old && <span className="kd-w-caption">{old}</span>}
    </div>
  );
}

/** At most `most` lines in their own order, dropping passed ones first. */
export function firstToSee(steps: Checks["steps"], most: number): Checks["steps"] {
  let over = steps.length - most;
  if (over <= 0) return steps;
  const kept = steps.filter((step) => {
    const drop = over > 0 && step.check === "passed";
    if (drop) over -= 1;
    return !drop;
  });
  return kept.slice(0, most);
}

/** GitHub CI (Figma 81:2273): the latest run on a branch, and the runs before it. */
export function GithubChecks(props: GithubWidgetProps) {
  return (
    <WithGithub
      core={props.core}
      size={props.size}
      words={{
        head: ["CI", "CI"],
        short: "Connect GitHub to see your checks.",
        long: "Sign in once in your browser to see checks for a repo and branch.",
      }}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithGithub>
  );
}
