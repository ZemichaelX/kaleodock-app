import type { ReactNode } from "react";
import { useCoreValue } from "../../ipc/useCoreValue";
import type { Account } from "./Connect";
import { busy, netlifyWords, settled, stageTone, stageWords, useDeploys } from "./deploys";
import type { Deploy, DeploysCore } from "./deploys";
import { NetlifyLogo, VercelLogo } from "./logos";
import { labelled } from "./tile";
import type { Frame, TileProps } from "./tile";
import { told } from "./words";
import { useMinute } from "../useMinute";

/** How the site stands. The dot goes amber while a new deploy is on its way; a press opens the site. */
function DeployTile({
  id,
  core,
  frame,
  name,
  logo,
  wordOf,
  connect,
  now: fixed,
}: {
  id: number;
  core: DeploysCore & {
    account: () => Promise<Account>;
    onAccount: (listener: (account: Account) => void) => Promise<() => void>;
  };
  frame: Frame;
  name: string;
  logo: ReactNode;
  wordOf: (deploy: Deploy) => string;
  /** A tile can start a sign-in; a token is pasted on the desktop. */
  connect?: { start: () => void; again: () => void };
  now: number | undefined;
}) {
  const account = useCoreValue(core.account, core.onAccount);
  const on = account?.state === "in";
  const { site, sites, reading } = useDeploys(id, core, on);
  const say = told(reading ?? sites, useMinute(fixed));
  if (!on) {
    const waiting = account?.state === "browser";
    const press = waiting ? connect?.again : connect?.start;
    return frame({
      label: waiting ? `Say yes on ${name}'s page in your browser` : connect ? `Connect ${name}` : `Add a ${name} token on the desktop`,
      ...(press && { onPress: press }),
      children: (
        <>
          {logo}
          <span className="dock-w-label">
            {account === null ? "" : waiting ? "In your browser" : connect ? "Connect" : "Add token"}
          </span>
        </>
      ),
    });
  }
  const deploys = reading?.health === "missing" ? [] : (reading?.value ?? []);
  const about = settled(deploys);
  const next = deploys.find((one) => one.production && busy(one));
  const to = about?.url ?? about?.logs ?? null;
  const dot = next ?? about;
  return frame({
    label: labelled(
      [`${name} deploys`, site?.name, about && wordOf(about), next && next !== about ? `${wordOf(next)} a new one` : null]
        .filter(Boolean)
        .join(", "),
      say,
    ),
    ...(to !== null && {
      onPress: () => {
        core.open(to);
      },
    }),
    children: (
      <>
        {logo}
        {about && dot ? (
          <>
            <span className="dock-w-figure kd-on-dock-word">{wordOf(about)}</span>
            {say ? (
              <span className="dock-w-label">{say.short}</span>
            ) : (
              <span className="kd-on-stage" data-tone={stageTone(dot)} />
            )}
          </>
        ) : (
          <span className="dock-w-label">{say?.short ?? (reading?.value ? "No deploys" : "Deploys")}</span>
        )}
      </>
    ),
  });
}

export function VercelTile({ id, core: { vercel }, frame, now }: TileProps) {
  return <DeployTile id={id} core={vercel} frame={frame} name="Vercel" logo={<VercelLogo size={20} />} wordOf={stageWords} now={now} />;
}

export function NetlifyTile({ id, core: { netlify }, frame, now }: TileProps) {
  return (
    <DeployTile
      id={id}
      core={netlify}
      frame={frame}
      name="Netlify"
      logo={<NetlifyLogo size={20} />}
      wordOf={netlifyWords}
      now={now}
      connect={{ start: netlify.connect, again: netlify.openCode }}
    />
  );
}
