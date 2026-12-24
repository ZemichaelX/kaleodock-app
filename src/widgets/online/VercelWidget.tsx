import { Icon } from "../../design/Icon";
import { useMinute } from "../useMinute";
import type { ServiceLook } from "./Connect";
import { DeployFrame, DeployRow, Ends, StageDot } from "./DeployParts";
import type { DeployFaceProps } from "./DeployParts";
import { busy, latest, settled, shortAge, stageTone, stageWords, whenMs } from "./deploys";
import type { Deploy, VercelCore } from "./deploys";
import { VercelLogo } from "./logos";
import { Chip } from "./parts";
import { WithToken } from "./WithToken";
import { ago, stale, took } from "./words";

const VERCEL: ServiceLook = { name: "Vercel", logo: (size) => <VercelLogo size={size} /> };

/** One uploaded from a PC has no branch, and may have no message. */
const branchOf = (deploy: Deploy) => deploy.branch ?? "Upload";
const titleOf = (deploy: Deploy) => deploy.title ?? "No commit message";

function Kind({ deploy }: { deploy: Deploy }) {
  return <Chip icon={deploy.production ? "rocket" : "branch"}>{deploy.production ? "Production" : "Preview"}</Chip>;
}

function Face({ id, size, core, now: fixed, openAccount }: DeployFaceProps<VercelCore> & { openAccount: () => void }) {
  const now = useMinute(fixed);
  return (
    <DeployFrame id={id} size={size} core={core} look={VERCEL} noun="project" openAccount={openAccount}>
      {({ deploys, reading, head }) => {
        const old = stale(reading, now);
        const about = size === "S" ? settled(deploys) : latest(deploys);
        if (!about) return null;
        if (size === "S") {
          const next = deploys.find((one) => one.production && busy(one));
          const to = about.url ?? about.logs;
          return (
            <div className="kd-on" data-size="S">
              {head()}
              <button
                type="button"
                className="kd-on-build"
                aria-label={`${stageWords(about)}. ${branchOf(about)}, ${ago(whenMs(about), now)}. Open it`}
                disabled={to === null}
                onClick={() => {
                  if (to !== null) core.open(to);
                }}
              >
                <span className="kd-on-stand-word">
                  <StageDot deploy={about} />
                  <span className={stageWords(about).length > 6 ? "kd-w-display-s kd-on-ink" : "kd-w-display-l kd-on-ink"}>{stageWords(about)}</span>
                </span>
                <Ends text={old ?? `${branchOf(about)},`} end={old ? undefined : ago(whenMs(about), now)} />
              </button>
              <div className="kd-on-last">
                {next && next !== about ? (
                  <Chip dot tone="warn">
                    {stageWords(next)}
                  </Chip>
                ) : (
                  <Kind deploy={about} />
                )}
              </div>
            </div>
          );
        }
        const rest = deploys.filter((one) => one !== about);
        const row = (deploy: Deploy) => (
          <DeployRow
            key={deploy.id}
            core={core}
            deploy={deploy}
            title={branchOf(deploy)}
            text={titleOf(deploy)}
            end={shortAge(whenMs(deploy), now)}
          />
        );
        if (size === "M") {
          const running = deploys.filter(busy).length;
          const more = rest.slice(1);
          const next = more[0];
          return (
            <div className="kd-on" data-size="M">
              {head(
                <Chip dot tone={running > 0 ? "warn" : stageTone(about)}>
                  {running > 0 ? `${String(running)} building` : stageWords(about)}
                </Chip>,
              )}
              <div className="kd-on-deploys">{[about, ...rest.slice(0, 1)].map(row)}</div>
              <div className="kd-on-quiet kd-on-last">
                {old ? (
                  <Ends small text={old} />
                ) : (
                  next && (
                    <Ends small text={`${String(more.length)} more: ${branchOf(next)},`} end={shortAge(whenMs(next), now)} />
                  )
                )}
              </div>
            </div>
          );
        }
        const facts = [
          branchOf(about),
          about.seconds === null ? null : `${took(about.seconds)} build`,
          about.by === null ? null : `by ${about.by}`,
        ];
        return (
          <div className="kd-on" data-size="L" data-gap="12">
            {head(<Kind deploy={about} />)}
            <div className="kd-on-about">
              <div className="kd-on-foot">
                <Chip dot tone={stageTone(about)}>
                  {stageWords(about)}
                </Chip>
                <span className="kd-w-label">{old ?? ago(whenMs(about), now)}</span>
              </div>
              <span className="kd-w-display-s kd-on-ink kd-on-clip" dir="auto" title={titleOf(about)}>
                {titleOf(about)}
              </span>
              <span className="kd-w-label kd-on-clip">{facts.filter(Boolean).join(", ")}</span>
              <div className="kd-on-about-buttons">
                {about.url !== null && (
                  <button
                    type="button"
                    className="kd-wbtn kd-w-title"
                    data-primary=""
                    onClick={() => {
                      if (about.url !== null) core.open(about.url);
                    }}
                  >
                    <Icon name="globe" size={16} />
                    Visit
                  </button>
                )}
                {about.logs !== null && (
                  <button
                    type="button"
                    className="kd-wbtn kd-w-title"
                    onClick={() => {
                      if (about.logs !== null) core.open(about.logs);
                    }}
                  >
                    Logs
                  </button>
                )}
              </div>
            </div>
            <div className="kd-on-deploys">{rest.slice(0, 3).map(row)}</div>
          </div>
        );
      }}
    </DeployFrame>
  );
}

/** Vercel deploys (Figma 80:1500): a project's latest deploys, by the user's own token. */
export function VercelWidget({ takeKeyboard, ...props }: DeployFaceProps<VercelCore> & { takeKeyboard: () => void }) {
  return (
    <WithToken
      core={props.core}
      size={props.size}
      look={VERCEL}
      takeKeyboard={takeKeyboard}
      words={{
        head: ["Vercel", "Vercel deploys"],
        short: "Add a Vercel token to see deploys.",
        long: "Create a token in your Vercel account settings, for just the team you want to watch, and paste it here. It stays on this PC.",
        noun: "token",
      }}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithToken>
  );
}
