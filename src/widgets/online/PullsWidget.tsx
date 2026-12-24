import { useState } from "react";
import { Icon } from "../../design/Icon";
import type { GithubCheck, GithubPull as Pull, GithubPulls as Pulls } from "../../ipc/bindings";
import { useOnline } from "./core";
import { CHECK_WORDS, CheckMark } from "./github";
import type { GithubCore, GithubWidgetProps } from "./github";
import { Chip, Head, Quiet, Tabs } from "./parts";
import { missing, plural, stale } from "./words";
import { GITHUB, WithGithub } from "./WithGithub";
import { useMinute } from "../useMinute";

function Row({ core, pull, comments }: { core: GithubCore; pull: Pull; comments?: boolean }) {
  const about = `#${String(pull.number)}, ${pull.repo}${pull.draft ? ", draft" : ""}`;
  const said = comments ? `${String(pull.comments)} ${plural(pull.comments, "comment")}` : null;
  return (
    <button
      type="button"
      className="kd-on-row"
      aria-label={[pull.title, about, said, CHECK_WORDS[pull.check]].filter((part) => part !== null).join(", ")}
      onClick={() => {
        core.open(pull.url);
      }}
    >
      <span className="kd-on-pull" data-draft={pull.draft ? "" : undefined}>
        <Icon name="pull-request" size={16} />
      </span>
      <span className="kd-on-row-text">
        <span className="kd-w-title kd-on-clip" dir="auto">{pull.title}</span>
        <span className="kd-w-caption kd-on-clip">{about}</span>
      </span>
      {comments && (
        <span className="kd-on-comments">
          <Icon name="chats" size={16} />
          <span className="kd-w-label">{pull.comments}</span>
        </span>
      )}
      <CheckMark check={pull.check} label={false} />
    </button>
  );
}

/** "Checks: 3 passing, 1 running, 1 failing", of the rows shown. */
export function checksLine(pulls: readonly Pull[]): string {
  const words: [GithubCheck, string][] = [
    ["passed", "passing"],
    ["running", "running"],
    ["failed", "failing"],
  ];
  const parts = words.flatMap(([check, word]) => {
    const count = pulls.filter((pull) => pull.check === check).length;
    return count > 0 ? [`${String(count)} ${word}`] : [];
  });
  return parts.length > 0 ? `Checks: ${parts.join(", ")}` : "No checks on these";
}

/** Those to review first, then the user's own, each once. */
export function inOrder(pulls: Pulls): Pull[] {
  const seen = new Set(pulls.review.map((pull) => pull.url));
  return [...pulls.review, ...pulls.mine.filter((pull) => !seen.has(pull.url))];
}

function Face({ size, calendar, core, now: fixed, openAccount }: GithubWidgetProps & { openAccount: () => void }) {
  const reading = useOnline(core.pulls, core.backOnline);
  const now = useMinute(fixed);
  const [picked, setPicked] = useState<"review" | "mine">("review");
  const number = new Intl.NumberFormat(calendar.locale);
  const heading = (children?: React.ReactNode, label = "Pull requests") => (
    <Head mark={GITHUB.logo(16)} label={label} opens="Your GitHub account" onOpen={openAccount}>
      {children}
    </Head>
  );
  const pulls = reading?.value;
  if (!pulls) return <Quiet size={size} head={heading()}>{missing("GitHub", reading)}</Quiet>;
  const old = stale(reading, now);

  if (size === "S") {
    const open = `${number.format(pulls.mineCount)} open`;
    const drafts = pulls.drafts > 0 ? `, ${number.format(pulls.drafts)} ${pulls.drafts === 1 ? "draft" : "drafts"}` : "";
    return (
      <div className="kd-on" data-size="S">
        {heading()}
        <div className="kd-on-low">
          <span className="kd-on-beside kd-on-review">
            <span className="kd-w-display-l">{number.format(pulls.reviewCount)}</span>
            <span className="kd-w-label">to review</span>
          </span>
          {old ? (
            <span className="kd-w-label">{old}</span>
          ) : (
            // "1,284 open, 36 drafts" is cut there: the drafts go first.
            <Chip dot>{open.length + drafts.length > 18 ? open : open + drafts}</Chip>
          )}
        </div>
      </div>
    );
  }

  if (size === "M") {
    const all = inOrder(pulls);
    const more = Math.max(0, pulls.reviewCount + pulls.mineCount - 2);
    const next = all[2];
    return (
      <div className="kd-on" data-size="M" data-gap="12">
        {heading(
          pulls.reviewCount > 0 ? (
            <Chip dot accent>{`${number.format(pulls.reviewCount)} to review`}</Chip>
          ) : (
            <Chip dot>Nothing to review</Chip>
          ),
        )}
        <div className="kd-on-rows">
          {all.length === 0 && <span className="kd-w-label">No open pull requests</span>}
          {all.slice(0, 2).map((pull) => (
            <Row key={pull.url} core={core} pull={pull} />
          ))}
        </div>
        <span className="kd-w-caption kd-on-clip kd-on-last">
          {old ?? (next ? `${number.format(more)} more: ${next.title}` : "")}
        </span>
      </div>
    );
  }

  const shown = (picked === "review" ? pulls.review : pulls.mine).slice(0, 5);
  return (
    <div className="kd-on" data-size="L">
      <div className="kd-on-stack">
        {heading(
          <Tabs
            label="Which pull requests"
            tabs={[
              ["review", "Review"],
              ["mine", "Mine"],
            ]}
            picked={picked}
            onPick={setPicked}
          />,
        )}
        <div className="kd-on-rows" data-gap="8">
          {shown.length === 0 && (
            <span className="kd-w-label">{picked === "review" ? "Nothing to review" : "No open pull requests"}</span>
          )}
          {shown.map((pull) => (
            <Row key={pull.url} core={core} pull={pull} comments />
          ))}
        </div>
      </div>
      <div className="kd-on-foot">
        <span className="kd-w-caption">{old ?? (shown.length > 0 ? checksLine(shown) : "")}</span>
      </div>
    </div>
  );
}

/** GitHub PRs (Figma 81:1369): what waits for a review, and the user's own. */
export function PullsWidget(props: GithubWidgetProps) {
  return (
    <WithGithub
      core={props.core}
      size={props.size}
      words={{
        head: ["Pull requests", "Pull requests"],
        short: "Connect GitHub to see your PRs.",
        long: "Sign in once in your browser to see open pull requests and their checks.",
      }}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithGithub>
  );
}
