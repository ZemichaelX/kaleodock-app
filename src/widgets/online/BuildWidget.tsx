import { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "../../design/Icon";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { wordsFor } from "../agenda";
import { useMinute } from "../NextEventWidget";
import { midnight } from "./agendaDays";
import { nameOf, result, shownSteps, story, tookMs, useBuild } from "./builds";
import type { BuildCore, BuildStep, BuildView, Project } from "./builds";
import { Start } from "./FeedParts";
import { Chip, Head, Quiet } from "./parts";

const DAY = 24 * 3_600_000;

/** Where the project's folder and its command go. */
function ProjectForm({
  size,
  core,
  project,
  takeKeyboard,
  onPick,
  onBack,
}: {
  size: WidgetSize;
  core: BuildCore;
  project: Project;
  takeKeyboard: () => void;
  onPick: (project: Project) => void;
  onBack: () => void;
}) {
  const [folder, setFolder] = useState(project.folder);
  const [command, setCommand] = useState(project.command);
  const [wrong, setWrong] = useState<"noFolder" | "noCommand" | null>(null);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    takeKeyboard();
    field.current?.focus();
  }, [takeKeyboard]);
  const words =
    wrong === "noFolder"
      ? size === "S"
        ? "No such folder"
        : "No such folder on this PC."
      : wrong === "noCommand"
        ? size === "S"
          ? "Not a command"
          : "That is not a one-line command."
        : null;
  return (
    <form
      className="kd-on kd-on-project"
      data-size={size}
      data-gap="8"
      onSubmit={(event) => {
        event.preventDefault();
        void core.find(folder, command).then((found) => {
          if (found.result === "project") onPick({ folder: found.folder, command: found.command });
          else setWrong(found.result);
        });
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") onBack();
      }}
    >
      <div className="kd-on-head">
        <Icon name="check-circle" size={16} />
        <span className="kd-w-label" role="status" data-failed={size === "S" && words ? "" : undefined}>
          {size === "S" ? (words ?? "Your build") : "Your build"}
        </span>
      </div>
      <label className="kd-agenda-field" data-failed={wrong === "noFolder" ? "" : undefined}>
        <input
          ref={field}
          className="kd-w-label"
          type="text"
          spellCheck={false}
          autoComplete="off"
          aria-label="The project's folder"
          placeholder={size === "S" ? "Folder" : "Folder, such as C:\\code\\fieldnote-web"}
          value={folder}
          onChange={(event) => {
            setFolder(event.target.value);
            setWrong(null);
          }}
        />
      </label>
      <label className="kd-agenda-field" data-failed={wrong === "noCommand" ? "" : undefined}>
        <input
          className="kd-w-label"
          type="text"
          spellCheck={false}
          autoComplete="off"
          aria-label="Its build or test command"
          placeholder={size === "S" ? "Command" : "Command, such as pnpm lint && pnpm test"}
          value={command}
          onChange={(event) => {
            setCommand(event.target.value);
            setWrong(null);
          }}
        />
      </label>
      {size === "L" && !words && (
        <span className="kd-w-body kd-on-quiet">
          It runs only when you press Run, with your rights, as if you typed it in Command Prompt. Use one that ends by
          itself, not a watch task. Each part between && is timed as a step.
        </span>
      )}
      {size === "L" && words && <span className="kd-w-caption kd-on-wrong">{words}</span>}
      <div className="kd-agenda-buttons">
        {size === "M" && <span className="kd-w-caption kd-on-wrong">{words}</span>}
        <button type="button" className="kd-wbtn kd-w-title" onClick={onBack}>
          Back
        </button>
        <button type="submit" className="kd-wbtn kd-w-title" data-primary="" disabled={folder.trim() === "" || command.trim() === ""}>
          Save
        </button>
      </div>
    </form>
  );
}

/** A bar for each of the last runs, green or red (Figma 268:27682). */
function Recent({ recent, tall }: { recent: readonly boolean[]; tall: boolean }) {
  return (
    <div className="kd-on-recent" aria-hidden="true" data-tall={tall ? "" : undefined}>
      {Array.from({ length: 10 }, (_, at) => {
        const passed = recent[at];
        return <span key={at} data-check={passed === undefined ? "empty" : passed ? "passed" : "failed"} />;
      })}
    </div>
  );
}

function lastWords(recent: readonly boolean[]): string {
  if (recent.length === 0) return "No builds yet";
  return recent.length === 1 ? "Last build" : `Last ${String(recent.length)} builds`;
}

const STEP_WORDS = { waiting: "Not reached", running: "Running", passed: "Passed", failed: "Failed" } as const;

function Step({ step }: { step: BuildStep }) {
  return (
    <div className="kd-on-step" data-state={step.state}>
      {step.state === "passed" ? (
        <Icon name="check-circle" size={16} />
      ) : step.state === "failed" ? (
        <Icon name="close-circle" size={16} />
      ) : (
        <span className="kd-on-step-dot" />
      )}
      <span className="kd-on-hidden">{STEP_WORDS[step.state]}</span>
      <span className="kd-on-code" title={step.command}>
        {step.command}
      </span>
      <span className="kd-w-label">
        {step.tookMs === null ? (step.state === "running" ? "Running" : "") : tookMs(step.tookMs)}
      </span>
    </div>
  );
}

/** Build status (Figma 268:27727): the user's own build or test command, and how it went. */
export function BuildWidget({
  id,
  size,
  calendar,
  core,
  takeKeyboard,
  now: fixed,
}: {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: BuildCore;
  takeKeyboard: () => void;
  now?: number | undefined;
}) {
  const { folder, command, change, view } = useBuild(id, core);
  const [editing, setEditing] = useState(false);
  const now = useMinute(fixed);
  const time = useMemo(() => wordsFor(calendar.locale, calendar.hour12).time, [calendar.locale, calendar.hour12]);

  if (editing) {
    return (
      <ProjectForm
        size={size}
        core={core}
        project={{ folder, command }}
        takeKeyboard={takeKeyboard}
        onPick={(project) => {
          change(() => project);
          setEditing(false);
        }}
        onBack={() => {
          setEditing(false);
        }}
      />
    );
  }
  if (folder === "") {
    return (
      <Start
        size={size}
        icon="check-circle"
        head={size === "S" ? "Build" : "Build status"}
        title="Pick a build"
        words={["See if your build passes.", "Pick a project on this PC and its build or test command, then run it from here."]}
        button={size === "S" ? "Add build" : "Add a build"}
        onStart={() => {
          setEditing(true);
        }}
      />
    );
  }

  const name = nameOf(folder);
  const going = view?.running ?? null;
  const run = going ?? view?.last ?? null;
  // A project that moved keeps its runs, but can't be run.
  const gone = view !== null && !view.found && !going;
  const { word, tone } = view ? result(view) : { word: "", tone: undefined };
  const head = (
    <Head
      mark={<Icon name="check-circle" size={16} />}
      label={size === "S" ? "Build" : name}
      name={`Build status, ${name}`}
      opens="Change the project"
      onOpen={() => {
        setEditing(true);
      }}
    >
      {size !== "S" &&
        run &&
        (gone ? (
          <Chip>Folder missing</Chip>
        ) : (
          <Chip dot tone={tone}>
            {word}
          </Chip>
        ))}
      {view && !gone && (
        <button
          type="button"
          className="kd-on-close kd-on-go"
          aria-label={going ? `Stop ${command}` : `Run ${command}`}
          title={going ? "Stop" : `Run ${command}`}
          onClick={() => {
            if (going) core.stop(folder, command);
            else core.run(folder, command);
          }}
        >
          {going ? <span className="kd-on-square" /> : <Icon name="play" size={16} />}
        </button>
      )}
    </Head>
  );
  if (!view || !run) {
    return (
      <Quiet size={size} head={head}>
        {!view ? "" : gone ? "The project's folder isn't there." : "Not run yet. Press play to run it."}
      </Quiet>
    );
  }
  const number = `Build ${String(run.number)}`;

  if (size === "S") {
    return (
      <div className="kd-on" data-size={size} title={`${name}: ${command}`}>
        {head}
        <span className="kd-w-display-s kd-on-verdict" data-tone={tone}>
          {word}
        </span>
        <span className="kd-w-label kd-on-last">
          {gone ? "Folder missing" : going ? number : `${number}, ${tookMs(run.tookMs)}`}
        </span>
      </div>
    );
  }
  if (size === "M") {
    return (
      <div className="kd-on" data-size={size}>
        {head}
        <div className="kd-on-build">
          <span className="kd-w-title kd-on-clip">{run.branch === null ? number : `${number} on ${run.branch}`}</span>
          <span className="kd-w-label kd-on-clip" title={command}>
            {story(run, going !== null)}
          </span>
        </div>
        <div className="kd-on-recents">
          <span className="kd-w-caption kd-on-quiet">{lastWords(view.recent)}</span>
          <Recent recent={view.recent} tall={false} />
        </div>
      </div>
    );
  }
  const { steps, more } = shownSteps(run, 5);
  const started = `started ${time(new Date(run.started ?? now))}`;
  return (
    <div className="kd-on" data-size={size}>
      {head}
      <div className="kd-on-build">
        <span className="kd-w-display-xl">{number}</span>
        <span className="kd-w-label kd-on-ink kd-on-clip">
          {run.branch === null ? started.replace(/^s/u, "S") : `${run.branch}, ${started}`}
        </span>
      </div>
      <div className="kd-on-steps">
        {steps.map((step, at) => (
          <Step key={`${String(at)}-${step.command}`} step={step} />
        ))}
        {more > 0 && <span className="kd-w-label kd-on-quiet">{`${String(more)} more steps`}</span>}
      </div>
      <div className="kd-on-recents">
        <div className="kd-on-foot">
          <span className="kd-w-caption kd-on-quiet">{lastWords(view.recent)}</span>
          {!going && <span className="kd-w-caption kd-on-quiet">{`Total ${tookMs(run.tookMs)}`}</span>}
        </div>
        <Recent recent={view.recent} tall />
      </div>
      <div className="kd-on-head">
        <Icon name="history" size={16} />
        <span className="kd-w-caption">{failureWords(view, calendar.locale, now)}</span>
      </div>
    </div>
  );
}

/** "Last failure: build 205, Thursday". */
function failureWords({ failure }: BuildView, locale: string, now: number): string {
  if (!failure) return "No failures yet";
  const at = failure.at ?? 0;
  const day =
    at >= midnight(now)
      ? "today"
      : new Intl.DateTimeFormat(locale, now - at < 6 * DAY ? { weekday: "long" } : { day: "numeric", month: "long" }).format(at);
  return `Last failure: build ${String(failure.number)}, ${day}`;
}
