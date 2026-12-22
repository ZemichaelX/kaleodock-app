import type { GithubStreak as Streak } from "../../ipc/bindings";
import { useOnline } from "./core";
import { GITHUB, WithGithub } from "./github";
import type { GithubWidgetProps } from "./github";
import { Chip, Head, Quiet } from "./parts";
import { missing, stale } from "./words";
import { useMinute } from "../NextEventWidget";

export const plural = (count: number, one: string): string => (count === 1 ? one : `${one}s`);

/** "2026-12-21" as a day in the calendar, wherever the PC is. */
const dayOf = (date: string): Date => new Date(`${date}T00:00:00Z`);

/** One square per day; the days run down each week, or along it at S. */
function Squares({
  days,
  weeks,
  cell,
  step,
  across,
  words,
}: {
  days: Streak["days"];
  weeks: number;
  cell: number;
  step: number;
  /** S: each week is a row. */
  across?: boolean;
  words: string;
}) {
  const [columns, rows] = across ? [7, weeks] : [weeks, 7];
  const size = (count: number) => (count - 1) * step + cell;
  return (
    <svg
      className="kd-on-squares"
      width={size(columns)}
      height={size(rows)}
      viewBox={`0 0 ${String(size(columns))} ${String(size(rows))}`}
      role="img"
      aria-label={words}
    >
      {days.map((day, at) => {
        const [column, row] = across ? [at % 7, Math.floor(at / 7)] : [Math.floor(at / 7), at % 7];
        return (
          <rect
            key={day.date}
            data-level={day.level}
            x={column * step}
            y={row * step}
            width={cell}
            height={cell}
            rx={across ? 3 : 2.5}
          />
        );
      })}
    </svg>
  );
}

/** Whole weeks to the one today is in: that one may have a day or six. */
function lastWeeks(days: Streak["days"], weeks: number): Streak["days"] {
  const thisWeek = days.length % 7 || 7;
  return days.slice(Math.max(0, days.length - (weeks - 1) * 7 - thisWeek));
}

/** The months over the grid, each where its first week starts. */
export function months(days: Streak["days"], locale: string): { column: number; name: string }[] {
  const name = new Intl.DateTimeFormat(locale, { month: "short", timeZone: "UTC" });
  const found: { column: number; name: string }[] = [];
  let last = "";
  for (let at = 0; at < days.length; at += 7) {
    const first = days[at];
    if (!first) break;
    const month = first.date.slice(0, 7);
    if (month === last) continue;
    last = month;
    const column = at / 7;
    const before = found.at(-1);
    // A month with a week or two left before the next has no room for its name.
    if (before && column - before.column < 3) found.pop();
    found.push({ column, name: name.format(dayOf(first.date)) });
  }
  const weeks = Math.ceil(days.length / 7);
  return found.filter(({ column }) => weeks - column >= 2);
}

function Grid({
  days,
  weeks,
  cell,
  step,
  locale,
  words,
}: {
  days: Streak["days"];
  weeks: number;
  cell: number;
  step: number;
  locale: string;
  words: string;
}) {
  return (
    <div className="kd-on-grid">
      <div className="kd-on-months" aria-hidden="true">
        {months(days, locale).map(({ column, name }) => (
          <span key={column} className="kd-w-caption" style={{ left: column * step }}>
            {name}
          </span>
        ))}
      </div>
      <Squares days={days} weeks={weeks} cell={cell} step={step} words={words} />
    </div>
  );
}

function Well({ label, value }: { label: string; value: string }) {
  return (
    <div className="kd-on-stat">
      <span className="kd-w-label">{label}</span>
      <span className="kd-w-display-s">{value}</span>
    </div>
  );
}

function Face({ size, calendar, core, now: fixed, openAccount }: GithubWidgetProps & { openAccount: () => void }) {
  const reading = useOnline(core.streak, core.backOnline);
  const now = useMinute(fixed);
  const number = new Intl.NumberFormat(calendar.locale);
  const heading = (label: string, big = false) => (
    <Head mark={GITHUB.logo(big ? 20 : 16)} label={label} opens="Your GitHub account" onOpen={openAccount} />
  );
  const streak = reading?.value;
  if (!streak) {
    return (
      <Quiet size={size} head={heading(size === "S" ? "GitHub streak" : "Streak")}>
        {missing("GitHub", reading)}
      </Quiet>
    );
  }
  const old = stale(reading, now);
  const days = "day streak";
  const words = (count: number) =>
    `${number.format(streak.current)} ${plural(streak.current, "day")} in a row. Contributions in the last ${String(count)} weeks`;

  if (size === "S") {
    return (
      <div className="kd-on" data-size="S">
        <div className="kd-on-streak-s">
          <span className="kd-on-number">
            <span className="kd-w-display-l">{number.format(streak.current)}</span>
            <span className="kd-w-label">{old ?? days}</span>
          </span>
          <button type="button" className="kd-on-change" aria-label="Your GitHub account" onClick={openAccount}>
            {GITHUB.logo(20)}
          </button>
        </div>
        <Squares days={streak.days.slice(-28)} weeks={4} cell={14} step={18} across words={words(4)} />
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kd-on" data-size="M">
        {heading("Streak")}
        <div className="kd-on-streak-m">
          <div className="kd-on-streak-side">
            <span className="kd-on-number">
              <span className="kd-w-display-l">{number.format(streak.current)}</span>
              <span className="kd-w-label">{old ?? days}</span>
            </span>
            <Chip icon="trophy">{`Best ${number.format(streak.best)} ${plural(streak.best, "day")}`}</Chip>
          </div>
          <Grid
            days={lastWeeks(streak.days, 16)}
            weeks={16}
            cell={9.26}
            step={11.78}
            locale={calendar.locale}
            words={words(16)}
          />
        </div>
      </div>
    );
  }

  // Four figures leave no room for the word.
  const count = (value: number) => `${number.format(value)}${value < 1000 ? ` ${plural(value, "day")}` : ""}`;
  return (
    <div className="kd-on" data-size="L">
      <div className="kd-on-head">
        <button type="button" className="kd-on-change" aria-label="Your GitHub account" onClick={openAccount}>
          {GITHUB.logo(20)}
          <span className="kd-w-title kd-on-clip">{streak.login}</span>
        </button>
        <Chip icon="calendar">Last 24 weeks</Chip>
      </div>
      <div className="kd-on-stack">
        <div className="kd-on-stats">
          <Well label="Streak" value={count(streak.current)} />
          <Well label="Best" value={count(streak.best)} />
          <Well label="Commits" value={number.format(streak.commits)} />
        </div>
        <Grid
          days={lastWeeks(streak.days, 24)}
          weeks={24}
          cell={10}
          step={13}
          locale={calendar.locale}
          words={words(24)}
        />
      </div>
      <div className="kd-on-foot">
        <span className="kd-w-caption">{old ?? "Contributions"}</span>
        <span className="kd-on-legend" aria-hidden="true">
          <span className="kd-w-caption">Less</span>
          {[0, 1, 2, 3, 4].map((level) => (
            <svg key={level} className="kd-on-squares" width="10" height="10">
              <rect data-level={level} width="10" height="10" rx="2.5" />
            </svg>
          ))}
          <span className="kd-w-caption">More</span>
        </span>
      </div>
    </div>
  );
}

/** GitHub streak (Figma 65:3879): days in a row, and the squares. */
export function StreakWidget(props: GithubWidgetProps) {
  return (
    <WithGithub
      core={props.core}
      size={props.size}
      words={{
        head: ["GitHub streak", "Streak"],
        short: "Connect GitHub to see your streak.",
        long: "Sign in once in your browser to see your streak and contribution grid.",
      }}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithGithub>
  );
}
