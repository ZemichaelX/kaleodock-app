import { Icon } from "../../design/Icon";
import { Small } from "../../dock/Small";
import { BUILD_WORDS, CHECK_SHORT, useBuild } from "./builds";
import { useGithub } from "./tile";
import type { TileProps } from "./tile";

/** How the latest build went; a press opens it on GitHub. */
export function BuildTile({ id, core: { github }, frame }: TileProps) {
  const { on, instead } = useGithub(github);
  const { repo, reading } = useBuild(id, github, on);
  if (!on) return frame(instead);
  const run = reading?.health === "missing" ? undefined : reading?.value?.runs[0];
  return frame({
    label:
      repo && run
        ? `Build status, ${repo.name}, ${repo.branch}: ${BUILD_WORDS[run.check]}, build ${String(run.number)}`
        : ["Build status", repo?.name].filter(Boolean).join(", "),
    ...(run && {
      onPress: () => {
        github.open(run.url);
      },
    }),
    children: (
      <>
        <span className="kd-on-check kd-on-check-ink" data-check={run?.check} data-side="glyph">
          <Icon name={run?.check === "failed" ? "close-circle" : "check-circle"} size={20} />
        </span>
        {run ? (
          <>
            <span className="dock-w-label kd-on-ink">{BUILD_WORDS[run.check]}</span>
            <span className="dock-w-label">{run.number}</span>
            <Small forms={[BUILD_WORDS[run.check], CHECK_SHORT[run.check]]} />
          </>
        ) : (
          <>
            <span className="dock-w-label">{repo ? "Build" : "Pick a repo"}</span>
            <Small forms={[repo ? "Build" : "No repo"]} />
          </>
        )}
      </>
    ),
  });
}
