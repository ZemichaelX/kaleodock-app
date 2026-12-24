// What every online tile in the dock is given, and draws with.
import type { ReactNode } from "react";
import { Icon } from "../../design/Icon";
import type { IconName } from "../../design/icons";
import { useFigure } from "../../dock/side";
import type { CalendarView } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import type { OnlineCore } from "./core";
import type { GithubCore } from "./github";
import { GithubLogo } from "./logos";
import type { Told } from "./words";

/** What a tile in the dock is given: the shell's own frame draws the pill, its menu and its press. */
export type Frame = (tile: { label: string; onPress?: () => void; children: ReactNode }) => ReactNode;

export interface TileProps {
  id: number;
  /** How the user writes times. */
  calendar: Pick<CalendarView, "locale" | "hour12">;
  core: OnlineCore;
  frame: Frame;
  /** For tests and the design shots. */
  now?: number | undefined;
}

/** A tile's icon, in ink 2 as on Figma's Size=Dock tiles; a logo, today's date and the stars keep ink 1. */
export function TileIcon({ name, accent = false }: { name: IconName; accent?: boolean }) {
  return <Icon name={name} size={20} className={accent ? "kd-on-dock-icon kd-on-dock-accent" : "kd-on-dock-icon"} />;
}

/**
 * A tile's figure, what belongs to it (a degree sign, " ms") in ink 2, and
 * its unit. What is wrong with it takes the unit's place, or the whole of
 * it before there is a figure.
 */
export function Figure({
  value,
  tail,
  unit,
  say,
}: {
  value?: string | null | undefined;
  tail?: string;
  unit?: string;
  say?: Told | null;
}) {
  const text = useFigure(value ?? "");
  const after = useFigure(tail ?? "");
  const beside = say?.short ?? (value ? unit : undefined);
  return (
    <>
      {value && (
        <span className="dock-w-figure">
          {text}
          {after && <span className="dock-w-unit">{after}</span>}
        </span>
      )}
      {beside && <span className="dock-w-label">{beside}</span>}
    </>
  );
}

/** What Narrator reads: the tile's words, and what is wrong. */
export const labelled = (label: string, say: Told | null): string => (say ? `${label}, ${say.long}` : label);

/**
 * The account in front of a tile. Not signed in, the tile offers to
 * connect: a press starts it, and the tile then shows the code to type.
 */
export function useGithub(core: GithubCore): { on: boolean; instead: Parameters<Frame>[0] } {
  const account = useCoreValue(core.account, core.onAccount);
  const code = account?.state === "code" ? account.code : null;
  return {
    on: account?.state === "in",
    instead: {
      label: code ? `Type ${code} on GitHub's page in your browser` : "Connect GitHub",
      onPress: code ? core.openCode : core.connect,
      children: (
        <>
          <GithubLogo size={20} />
          <span className="dock-w-label">{account === null ? "" : (code ?? "Connect")}</span>
        </>
      ),
    },
  };
}
