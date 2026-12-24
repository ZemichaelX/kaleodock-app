// What every online tile in the dock is given, and draws with.
import type { ReactNode } from "react";
import { Fit, Small } from "../../dock/Small";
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

/** A tile's figure and its unit. A small tile leaves the unit out, and writes the first of `short` that fits when the figure doesn't. */
export function Figure({ value, unit, short }: { value: string; unit?: string; short?: readonly string[] }) {
  return (
    <>
      <Fit figure={value} short={short} />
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
          {/* "WDJB-MJHT" breaks after its hyphen, to be read whole. */}
          {account && <Small forms={code ? [code.replace("-", "-\u200b")] : ["Connect", "Sign in"]} />}
        </>
      ),
    },
  };
}
