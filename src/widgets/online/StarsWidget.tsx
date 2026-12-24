import { useState } from "react";
import { Icon } from "../../design/Icon";
import type { GithubCurve as Curve } from "../../ipc/bindings";
import { useOnline } from "./core";
import type { GithubWidgetProps } from "./github";
import { Chip, Head, Quiet, Tabs } from "./parts";
import { missing, plural, stale } from "./words";
import { GITHUB, WithGithub } from "./WithGithub";
import { useMinute } from "../useMinute";

/**
 * The count over time, from its lowest at the bottom to its highest at the
 * top. A curve that moves less than `least` sits in the middle of that.
 */
export function curvePath(
  points: readonly number[],
  width: number,
  height: number,
  least = 0,
): { line: string; area: string } {
  if (points.length < 2) return { line: "", area: "" };
  const lowest = Math.min(...points);
  const moved = Math.max(...points) - lowest;
  const range = Math.max(moved, least);
  const low = lowest - (range - moved) / 2;
  const step = width / (points.length - 1);
  // 2 px clear above the line, and a flat line sits on the floor.
  const xy = points.map((point, at) => {
    const share = range === 0 ? 0 : (point - low) / range;
    return `${(at * step).toFixed(1)},${(height - 1 - share * (height - 3)).toFixed(1)}`;
  });
  const line = `M${xy.join("L")}`;
  return { line, area: `${line}L${String(width)},${String(height)}L0,${String(height)}Z` };
}

function Chart({ curve, width, height, words }: { curve: Curve; width: number; height: number; words: string }) {
  const { line, area } = curvePath(curve.points, width, height);
  return (
    <svg
      className="kd-on-curve"
      width={width}
      height={height}
      viewBox={`0 0 ${String(width)} ${String(height)}`}
      role="img"
      aria-label={words}
    >
      <path className="kd-on-curve-area" d={area} />
      <path className="kd-on-curve-line" d={line} />
    </svg>
  );
}

function Face({ size, calendar, core, now: fixed, openAccount }: GithubWidgetProps & { openAccount: () => void }) {
  const reading = useOnline(core.stars, core.backOnline);
  const now = useMinute(fixed);
  const [span, setSpan] = useState<"month" | "year">("month");
  const number = new Intl.NumberFormat(calendar.locale);
  const heading = (children?: React.ReactNode) => (
    <Head mark={GITHUB.logo(16)} label="Stars" opens="Your GitHub account" onOpen={openAccount}>
      {children}
    </Head>
  );
  const stars = reading?.value;
  const first = stars?.repos[0];
  if (!stars || !first) {
    return (
      <Quiet size={size} head={heading()}>
        {stars ? "No repositories this sign-in can see." : missing("GitHub", reading)}
      </Quiet>
    );
  }
  const old = stale(reading, now);
  const rise = (count: number, when: string) =>
    count > 0 ? (
      <Chip icon="arrow-up" tone="up">
        {`${number.format(count)} ${when}`.trim()}
      </Chip>
    ) : (
      <Chip>{when === "" ? "0" : `None ${when}`}</Chip>
    );
  const since = (curve: Curve) => `${number.format(curve.days)} ${curve.days === 1 ? "day" : "days"} ago`;

  if (size === "S") {
    return (
      <div className="kd-on" data-size="S">
        {heading()}
        <span className="kd-on-number">
          <span className="kd-w-display-l">{number.format(first.count)}</span>
          <span className="kd-w-label kd-on-clip">{old ?? first.name}</span>
        </span>
        <span className="kd-on-last">{rise(first.week, "this week")}</span>
      </div>
    );
  }

  if (size === "M") {
    // Beside the chart there is room for five figures: "128K" after that.
    // "1,284 this week" is wider than its column: the chart gives way.
    const width = first.week >= 1000 ? 168 : 191;
    const short = new Intl.NumberFormat(calendar.locale, { notation: first.count < 100_000 ? "standard" : "compact" });
    return (
      <div className="kd-on" data-size="M">
        {heading()}
        <div className="kd-on-stars-m">
          <div className="kd-on-stars-side">
            <span className="kd-w-display-l">{short.format(first.count)}</span>
            {rise(first.week, "this week")}
          </div>
          {stars.month && (
            <div className="kd-on-stars-chart" style={{ width }}>
              <Chart curve={stars.month} width={width} height={84} words={`${first.name}, ${number.format(stars.month.new)} new stars`} />
              <div className="kd-on-foot">
                <span className="kd-w-caption">{since(stars.month)}</span>
                <span className="kd-w-caption">{old ?? "Today"}</span>
              </div>
            </div>
          )}
        </div>
      </div>
    );
  }

  const curve = stars[span];
  return (
    <div className="kd-on" data-size="L">
      <div className="kd-on-stack">
        {heading(
          <Tabs
            label="How far back"
            tabs={[
              ["month", "30D"],
              ["year", "1Y"],
            ]}
            picked={span}
            onPick={setSpan}
          />,
        )}
        <div className="kd-on-foot" data-low="">
          <span className="kd-w-display-xl">{number.format(first.count)}</span>
          {curve &&
            rise(
              curve.new,
              // The core reads a few hundred stars back, so a busy year is cut short.
              span === "month"
                ? "this month"
                : curve.days < 365
                  ? `in ${number.format(curve.days)} days`
                  : "this year",
            )}
        </div>
        {curve && (
          <Chart curve={curve} width={310} height={76} words={`${first.name}, ${number.format(curve.new)} new stars`} />
        )}
        <div className="kd-on-rows" data-gap="8">
          {stars.repos.map((repo) => (
            <button
              key={repo.fullName}
              type="button"
              className="kd-on-row"
              aria-label={`${repo.name}, ${number.format(repo.count)} ${plural(repo.count, "star")}, ${repo.week > 0 ? number.format(repo.week) : "none"} this week`}
              onClick={() => {
                core.open(`https://github.com/${repo.fullName}`);
              }}
            >
              <Icon name="star" size={16} />
              <span className="kd-on-row-text">
                <span className="kd-w-title kd-on-clip">{repo.name}</span>
              </span>
              <span className="kd-w-title kd-on-count">{number.format(repo.count)}</span>
              {rise(repo.week, "")}
            </button>
          ))}
        </div>
      </div>
      {old && <span className="kd-w-caption kd-on-last">{old}</span>}
    </div>
  );
}

/** GitHub stars (Figma 81:2783): the most starred repository, and how it grew. */
export function StarsWidget(props: GithubWidgetProps) {
  return (
    <WithGithub
      core={props.core}
      size={props.size}
      words={{
        head: ["Stars", "Stars"],
        short: "Connect GitHub to see your stars.",
        long: "Sign in once in your browser to see stars on your repos.",
      }}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithGithub>
  );
}
