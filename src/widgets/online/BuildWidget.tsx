import { useCallback, useMemo, useState } from "react";
import { Icon } from "../../design/Icon";
import type { GithubRepo as Repo, GithubRun_Serialize as Run, GithubStep_Serialize as Step } from "../../ipc/bindings";
import { wordsFor } from "../agenda";
import { midnight } from "./agendaDays";
import { BUILD_WORDS, ended, story, tookSeconds, useBuild } from "./builds";
import { firstToSee } from "./ChecksWidget";
import { Connected } from "./Connect";
import { useOnline } from "./core";
import { Start } from "./FeedParts";
import { checkTone } from "./github";
import type { GithubCore, GithubWidgetProps } from "./github";
import { Chip, Head, Quiet } from "./parts";
import { missing, stale } from "./words";
import { useMinute } from "../useMinute";
import { GITHUB, WithGithub } from "./WithGithub";

const DAY = 24 * 3_600_000;
/** How many builds the bars show. */
const BARS = 10;

/** One list to pick from: a repository, or a branch. */
function Choices<T>({
  label,
  items,
  keyOf,
  nameOf,
  picked,
  onPick,
}: {
  label: string;
  items: readonly T[];
  keyOf: (item: T) => string;
  nameOf: (item: T) => string;
  picked: string | undefined;
  onPick: (item: T) => void;
}) {
  return (
    <div className="kd-on-list" role="listbox" aria-label={label}>
      {items.map((item) => (
        <button
          key={keyOf(item)}
          type="button"
          role="option"
          aria-selected={keyOf(item) === picked}
          className="kd-on-pick kd-w-label"
          title={keyOf(item)}
          onClick={() => {
            onPick(item);
          }}
        >
          <span className="kd-on-clip">{nameOf(item)}</span>
          {keyOf(item) === picked && <Icon name="check" size={16} />}
        </button>
      ))}
    </div>
  );
}

/** Picks a repository, then its branch: the default one first, then those that ran lately. */
function Picker({ core, picked, onPick }: { core: GithubCore; picked: Repo | null; onPick: (repo: Repo) => void }) {
  const [repo, setRepo] = useState<Repo | null>(null);
  const repos = useOnline(repo ? null : core.repos, core.backOnline);
  const fullName = repo?.fullName;
  const read = useMemo(() => (fullName === undefined ? null : () => core.branches(fullName)), [core, fullName]);
  const branches = useOnline(read, core.backOnline);
  if (repo) {
    const names = [repo.branch, ...(branches?.value ?? []).filter((branch) => branch !== repo.branch)];
    const same = repo.fullName === picked?.fullName;
    return (
      <>
        <span className="kd-w-caption kd-on-clip kd-on-list-name">{`Branch of ${repo.name}`}</span>
        <Choices
          label={`Branch of ${repo.name}`}
          items={names}
          keyOf={(branch) => branch}
          nameOf={(branch) => (branch === repo.branch ? `${branch} (default)` : branch)}
          picked={same ? picked.branch : undefined}
          onPick={(branch) => {
            onPick({ ...repo, branch });
          }}
        />
      </>
    );
  }
  if (!repos?.value) return <span className="kd-w-label kd-on-wrap">{missing("GitHub", repos)}</span>;
  if (repos.value.length === 0) {
    return <span className="kd-w-label kd-on-wrap">No repositories this sign-in can see.</span>;
  }
  return (
    <Choices
      label="Repository"
      items={repos.value}
      keyOf={(one) => one.fullName}
      nameOf={(one) => one.name}
      picked={picked?.fullName}
      onPick={setRepo}
    />
  );
}

/** A bar for each of the last builds, green or red (Figma 268:27682), oldest first. */
function Recent({ runs, tall }: { runs: readonly Run[]; tall: boolean }) {
  const shown = runs.slice(0, BARS).reverse();
  return (
    <div className="kd-on-recent" aria-hidden="true" data-tall={tall ? "" : undefined}>
      {Array.from({ length: BARS }, (_, at) => (
        <span key={at} data-check={shown[at]?.check ?? "empty"} />
      ))}
    </div>
  );
}

function lastWords(count: number): string {
  if (count === 0) return "None finished yet";
  return count === 1 ? "Last build" : `Last ${String(Math.min(count, BARS))} builds`;
}

const STEP_WORDS = { none: "Waiting", running: "Running", passed: "Passed", failed: "Failed", stopped: "Stopped" } as const;

function Line({ step }: { step: Step }) {
  return (
    <div className="kd-on-job" data-check={step.check}>
      {step.check === "passed" || step.check === "failed" ? (
        <Icon name={step.check === "passed" ? "check-circle" : "close-circle"} size={16} />
      ) : (
        <span className="kd-on-job-dot" />
      )}
      <span className="kd-on-hidden">{STEP_WORDS[step.check]}</span>
      <span className="kd-w-label kd-on-ink kd-on-clip" title={step.name}>
        {step.name}
      </span>
      <span className="kd-w-label">
        {step.check === "running" ? "Running" : step.seconds === null ? "" : tookSeconds(step.seconds)}
      </span>
    </div>
  );
}

function Face({ id, size, calendar, core, now: fixed }: GithubWidgetProps) {
  const { repo, change, reading } = useBuild(id, core, true);
  const [picking, setPicking] = useState(false);
  const now = useMinute(fixed);
  const time = useMemo(() => wordsFor(calendar.locale, calendar.hour12).time, [calendar.locale, calendar.hour12]);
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
            change(() => next);
            done();
          }}
        />
      </Connected>
    );
  }
  if (!repo) {
    return (
      <Start
        size={size}
        icon="check-circle"
        head={size === "S" ? "Build" : "Build status"}
        title="Pick a repo"
        words={["See if its build passes.", "See if the latest build passes on GitHub Actions, for a repo and branch you pick."]}
        button="Pick a repo"
        onStart={() => {
          setPicking(true);
        }}
      />
    );
  }

  const gone = reading?.health === "missing";
  const read = gone ? null : reading?.value;
  const run = read?.runs[0];
  const tone = run && checkTone(run.check);
  const head = (
    <Head
      mark={<Icon name="check-circle" size={16} />}
      label={size === "S" ? "Build" : repo.name}
      name={`Build status, ${repo.name}, ${repo.branch}`}
      opens="Choose another repository or branch"
      onOpen={() => {
        setPicking(true);
      }}
    >
      {size !== "S" && run && (
        <Chip dot tone={tone}>
          {BUILD_WORDS[run.check]}
        </Chip>
      )}
    </Head>
  );
  if (!read || !run) {
    return (
      <Quiet size={size} head={head}>
        {gone
          ? size === "S"
            ? "Repo gone, or not yours to see."
            : `${repo.name} is gone, or this sign-in can't see it. Press its name to pick another.`
          : read
            ? `No builds on ${repo.branch} yet.`
            : missing("GitHub", reading)}
      </Quiet>
    );
  }
  const old = reading && stale(reading, now);
  const number = `Build ${String(run.number)}`;
  const open = () => {
    core.open(run.url);
  };

  if (size === "S") {
    return (
      <div className="kd-on" data-size={size} title={`${repo.name}, ${repo.branch}`}>
        {head}
        <button
          type="button"
          className="kd-on-build kd-on-build-s"
          aria-label={`${BUILD_WORDS[run.check]}. ${number} on ${repo.branch}. Open it on GitHub`}
          onClick={open}
        >
          <span className="kd-w-display-s kd-on-verdict" data-tone={tone}>
            {BUILD_WORDS[run.check]}
          </span>
          <span className="kd-w-label">{old ?? (run.seconds === null ? number : `${number}, ${tookSeconds(run.seconds)}`)}</span>
        </button>
      </div>
    );
  }
  const finished = ended(read.runs);
  const started = time(new Date(run.startedMs ?? now));
  if (size === "M") {
    return (
      <div className="kd-on" data-size={size}>
        {head}
        <button type="button" className="kd-on-build" title="Open it on GitHub" onClick={open}>
          <span className="kd-w-title kd-on-clip">{`${number} on ${repo.branch}`}</span>
          <span className="kd-w-label kd-on-clip">{old ?? story(read, started)}</span>
        </button>
        <div className="kd-on-recents">
          <span className="kd-w-caption kd-on-quiet">{lastWords(finished.length)}</span>
          <Recent runs={finished} tall={false} />
        </div>
      </div>
    );
  }
  return (
    <div className="kd-on" data-size={size}>
      {head}
      <button type="button" className="kd-on-build" title="Open it on GitHub" onClick={open}>
        <span className="kd-w-display-xl">{number}</span>
        <span className="kd-w-label kd-on-ink kd-on-clip">{`${repo.branch}, started ${started}`}</span>
      </button>
      <div className="kd-on-jobs">
        {firstToSee(read.steps, 5).map((step, at) => (
          <Line key={`${String(at)}-${step.name}`} step={step} />
        ))}
      </div>
      <div className="kd-on-recents">
        <div className="kd-on-foot">
          <span className="kd-w-caption kd-on-quiet">{lastWords(finished.length)}</span>
          {run.seconds !== null && <span className="kd-w-caption kd-on-quiet">{`Total ${tookSeconds(run.seconds)}`}</span>}
        </div>
        <Recent runs={finished} tall />
      </div>
      <div className="kd-on-head">
        <Icon name="history" size={16} />
        <span className="kd-w-caption">{old ?? failureWords(finished, calendar.locale, now)}</span>
      </div>
    </div>
  );
}

/** "Last failure: build 205, Thursday", among the builds read. */
function failureWords(finished: readonly Run[], locale: string, now: number): string {
  const failure = finished.find((run) => run.check === "failed");
  if (!failure) return finished.length > 1 ? `No failures in the last ${String(finished.length)} builds` : "No failures yet";
  const at = (failure.startedMs ?? 0) + (failure.seconds ?? 0) * 1000;
  const day =
    at >= midnight(now)
      ? "today"
      : new Intl.DateTimeFormat(locale, now - at < 6 * DAY ? { weekday: "long" } : { day: "numeric", month: "long" }).format(at);
  return `Last failure: build ${String(failure.number)}, ${day}`;
}

/** Build status (Figma 268:27727): the latest GitHub Actions run on a branch the user picks. */
export function BuildWidget(props: GithubWidgetProps) {
  return (
    <WithGithub
      core={props.core}
      size={props.size}
      words={{
        head: ["Build", "Build status"],
        short: "Connect GitHub to see your builds.",
        long: "Sign in once in your browser to see if a repo's latest build passes.",
      }}
    >
      {() => <Face {...props} />}
    </WithGithub>
  );
}
