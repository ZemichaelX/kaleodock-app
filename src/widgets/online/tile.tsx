// What every online tile in the dock is given, and draws with.
import type { ReactNode } from "react";
import { useFigure } from "../../dock/side";
import type { CalendarView } from "../../ipc/bindings";
import { useCoreValue } from "../../ipc/useCoreValue";
import type { OnlineCore } from "./core";
import type { GithubCore } from "./github";
import { GithubLogo } from "./logos";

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

export function Figure({ value, unit }: { value: string; unit?: string }) {
  const text = useFigure(value);
  return (
    <>
      <span className="dock-w-figure">{text}</span>
      {unit && <span className="dock-w-label">{unit}</span>}
    </>
  );
}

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
