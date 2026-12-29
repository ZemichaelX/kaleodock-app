import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { apart } from "../apart";
import type { LocalCore, Repo } from "./core";
import { agoText, dayOrTime } from "./files";
import { fitted } from "./figure";
import { apartText, changedText, fromText, repoStore, useRepo } from "./git";
import { Glyph } from "./Glyph";
import { Chip, GlyphButton, Head, TextButton, Trio, Well } from "./parts";
import { useStore } from "./store";
import { useTick } from "./ticker";
import { useCopied } from "./useCopied";

interface GitWidgetProps {
  id: number;
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "git" | "copyText">;
  /** For tests and the design shots. */
  repo?: Repo;
  now?: number;
}

/** How many files L has room for. */
const ROWS = 4;

/** The repository's name; a press picks another folder. */
function Name({ name, onPick }: { name: string; onPick: () => void }) {
  return (
    <button type="button" className="kl-plain" aria-label={`${name}. Choose another folder`} title="Choose another folder" onClick={onPick}>
      <span className="kl-title kd-w-label">
        <Glyph name="branch" />
        <span>{name}</span>
      </span>
    </button>
  );
}

/**
 * Git branch (Figma 268:27005): the branch a folder is on, how far it is
 * from the main one, and what changed. Read from the folder's own files;
 * git isn't run and nothing is fetched.
 */
export function GitWidget({ id, size, calendar, core, repo: fixed, now: fixedNow }: GitWidgetProps) {
  const [{ folder }, follow] = useStore(repoStore, id, undefined);
  const repo = useRepo(core, folder, fixed);
  const now = useTick("minute", fixedNow);
  const [copied, copy] = useCopied(core.copyText);
  const pick = () => {
    void core.git?.pick().then((picked) => {
      if (picked !== null) follow(() => ({ folder: picked }));
    });
  };

  if (!repo) {
    const waiting = folder !== null && repo === undefined;
    const words = folder === null ? "Follow a project that uses Git." : size === "S" ? "No Git project in that folder." : "There is no Git project in that folder. It may have been moved.";
    return (
      <div className="kl" data-size={size}>
        <Head icon="branch" title="Git branch" />
        {waiting ? null : (
          <>
            <span className="kd-w-label kl-say">{words}</span>
            <span className="kl-foot">
              <TextButton primary onClick={pick}>
                Choose folder
              </TextButton>
            </span>
          </>
        )}
      </div>
    );
  }

  const { branch, last } = repo;
  const away = repo.loose ? "Not on a branch" : apartText(repo);
  const { ahead, behind } = repo.apart ?? { ahead: 0, behind: 0 };
  const changed = changedText(repo);

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="branch" title="Branch" />
        <span className="kl-stack kl-gap-8">
          <span className="kd-w-display-s kl-git-name" title={branch}>
            {branch}
          </span>
          <span className="kl-git-chips">
            {ahead > 0 ? (
              <Chip icon="arrow-up" state="ok">
                {`${String(ahead)} ahead`}
              </Chip>
            ) : null}
            {behind > 0 ? <Chip>{`${String(behind)} behind`}</Chip> : null}
            {ahead + behind > 0 || away === null ? null : <Chip>{away}</Chip>}
          </span>
        </span>
        <span className="kl-foot kl-git-foot">
          <button type="button" className="kl-plain" aria-label={`${repo.name}. Choose another folder`} title="Choose another folder" onClick={pick}>
            <span className="kd-w-caption kl-cut">{repo.name}</span>
          </button>
        </span>
      </div>
    );
  }

  if (size === "M") {
    const facts = [
      { word: "Ahead", figure: repo.apart ? String(repo.apart.ahead) : "–" },
      { word: "Behind", figure: repo.apart ? String(repo.apart.behind) : "–" },
      { word: "Last commit", figure: last ? dayOrTime(calendar, last.at, now) : "None" },
    ];
    // The day takes what it needs, and leaves the others room for four digits.
    const [ahead = "", behind = "", when = ""] = facts.map(({ figure }) => figure);
    const fits = fitted(when, 120, "s") !== null && Math.max(ahead.length, behind.length) <= 4;
    return (
      <div className="kl kl-git-m" data-size="M">
        <span className="kl-head">
          <Name name={repo.name} onPick={pick} />
          {changed ? <Chip icon="file">{changed}</Chip> : null}
        </span>
        <span className={`${branch.length > 16 ? "kd-w-display-m" : "kd-w-display-l"} kl-git-line`} title={branch}>
          {branch}
        </span>
        <Trio look={fits ? "display-s" : "title"} above items={facts} />
      </div>
    );
  }

  const rows = repo.files.slice(0, ROWS);
  const more = (repo.changed ?? 0) - rows.length;
  const from = fromText(repo);
  // The figures stay when the other branch has a long name.
  const comma = from.includes(", ") ? from.indexOf(", ") : from.length;
  return (
    <div className="kl kl-git-l" data-size="L">
      <span className="kl-head">
        <Name name={repo.name} onPick={pick} />
        <GlyphButton
          icon={copied ? "check" : "copy"}
          label={copied ? "Copied" : "Copy the branch’s name"}
          accent={copied}
          onClick={() => {
            copy(branch);
          }}
        />
      </span>
      <span className="kl-stack kl-gap-8">
        <span className={`${branch.length > 13 ? "kd-w-display-m" : "kd-w-display-xl"} kl-git-line`} title={branch}>
          {branch}
        </span>
        <span className="kd-w-label kl-ago" title={from}>
          <span className="kl-cut" title={from.slice(0, comma)}>
            {from.slice(0, comma)}
          </span>
          <span>{from.slice(comma)}</span>
        </span>
      </span>
      {repo.changed === null ? (
        <span className="kd-w-label kl-say">This folder is too big to look for changes in.</span>
      ) : rows.length === 0 ? (
        <span className="kd-w-label kl-say">No changes since the last commit.</span>
      ) : (
        <span className="kl-git-files" role="list">
          {rows.map(({ path, lines }) => (
            <span key={path} role="listitem" aria-label={[path, lines?.added ? `${String(lines.added)} added` : "", lines?.removed ? `${String(lines.removed)} removed` : ""].filter(Boolean).join(", ")}>
              {/* The file's own name is at the end: that end stays when there is no room. */}
              <span className="kl-mono kl-git-path" title={path}>
                <bdi>{path}</bdi>
              </span>
              {lines && lines.added > 0 ? <span className="kd-w-label kl-git-added">+{lines.added}</span> : null}
              {lines && lines.removed > 0 ? <span className="kd-w-label kl-git-removed">−{lines.removed}</span> : null}
            </span>
          ))}
          {more > 0 ? <span className="kd-w-caption">{`+${String(more)} more`}</span> : null}
        </span>
      )}
      {last ? (
        <Well className="kl-git-last">
          <span className="kd-w-title kl-cut" title={last.title}>
            {last.title}
          </span>
          <span className="kd-w-caption kl-cut">{`Last commit by ${last.mine ? "you" : apart(last.author)}, ${agoText(calendar, last.at, now).replace(/^(Just|Yesterday)/, (word) => word.toLowerCase())}`}</span>
        </Well>
      ) : null}
    </div>
  );
}
