import { Icon } from "../../design/Icon";
import { nameOf, result, useBuild } from "./builds";
import type { TileProps } from "./tiles";

/** How the last build went; a press runs it, unless it is running. */
export function BuildTile({ id, core: { builds }, frame }: TileProps) {
  const { folder, command, view } = useBuild(id, builds);
  const run = view?.running ?? view?.last;
  const { word, tone } = view ? result(view) : { word: "", tone: undefined };
  const ready = view?.found === true && view.running === null;
  return frame({
    label: [folder === "" ? "Build status" : `Build status, ${nameOf(folder)}`, word, run ? `build ${String(run.number)}` : ""]
      .filter(Boolean)
      .join(", ")
      .concat(ready ? `. Run ${command}` : ""),
    ...(ready && {
      onPress: () => {
        builds.run(folder, command);
      },
    }),
    children: (
      <>
        <Icon name="check-circle" size={20} />
        {word !== "" && (
          <span className="dock-w-label kd-on-ink" data-tone-ink={tone}>
            {word}
          </span>
        )}
        {run && <span className="dock-w-label">{run.number}</span>}
      </>
    ),
  });
}
