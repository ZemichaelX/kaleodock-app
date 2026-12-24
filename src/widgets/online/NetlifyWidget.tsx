import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import { wordsFor } from "../agenda";
import { useMinute } from "../useMinute";
import type { ServiceLook } from "./Connect";
import { DeployFrame, DeployRow, StageDot } from "./DeployParts";
import type { DeployFaceProps } from "./DeployParts";
import { busy, latest, left, live, netlifyWords, settled, since, stageTone, whenMs } from "./deploys";
import type { Deploy, NetlifyCore } from "./deploys";
import { NetlifyLogo } from "./logos";
import { Chip } from "./parts";
import { WithAccount } from "./WithAccount";
import { ago, stale } from "./words";

const NETLIFY: ServiceLook = { name: "Netlify", logo: (size) => <NetlifyLogo size={size} /> };

const branchOf = (deploy: Deploy) => deploy.branch ?? "Upload";
const titleOf = (deploy: Deploy) => deploy.title ?? "No commit message";

const STEPS = ["Start", "Build", "Deploy", "Done"];

/** How far one is, in Netlify's four steps. */
function Progress({ deploy }: { deploy: Deploy }) {
  const at = { waiting: 0, building: 1, deploying: 2, ready: 4, failed: 0, stopped: 0 }[deploy.stage];
  return (
    <div className="kd-on-way" role="img" aria-label={at > 3 ? "Done" : `Step ${String(at + 1)} of 4: ${STEPS[at] ?? ""}`}>
      <div className="kd-on-way-bars">
        {STEPS.map((step, index) => (
          <span key={step} data-step={index < at ? "done" : index === at ? "now" : undefined} />
        ))}
      </div>
      <div className="kd-on-foot">
        {STEPS.map((step, index) => (
          <span key={step} className="kd-w-caption" data-now={index === at ? "" : undefined}>
            {step}
          </span>
        ))}
      </div>
    </div>
  );
}

function Face({
  id,
  size,
  calendar,
  core,
  now: fixed,
  openAccount,
}: DeployFaceProps<NetlifyCore> & { openAccount: () => void }) {
  const now = useMinute(fixed);
  const time = useMemo(() => wordsFor(calendar.locale, calendar.hour12).time, [calendar.locale, calendar.hour12]);
  return (
    <DeployFrame id={id} size={size} core={core} look={NETLIFY} noun="site" openAccount={openAccount}>
      {({ deploys, reading, head }) => {
        const old = stale(reading, now);
        const about = size === "S" ? settled(deploys) : latest(deploys);
        if (!about) return null;
        const to = about.url ?? about.logs;
        const open = () => {
          if (to !== null) core.open(to);
        };
        if (size === "S") {
          const next = deploys.find((one) => one.production && busy(one));
          return (
            <div className="kd-on" data-size="S">
              {head()}
              <button
                type="button"
                className="kd-on-build"
                aria-label={`${netlifyWords(about)}. ${titleOf(about)}, ${ago(whenMs(about), now)}. Open it`}
                disabled={to === null}
                onClick={open}
              >
                <span className="kd-on-stand-word">
                  <StageDot deploy={about} />
                  <span className="kd-w-display-s kd-on-ink">{netlifyWords(about)}</span>
                </span>
                <span className="kd-w-label kd-on-clip" dir="auto">{titleOf(about)}</span>
                <span className="kd-w-label kd-on-clip">{old ?? ago(whenMs(about), now)}</span>
              </button>
              <div className="kd-on-last">
                {next && next !== about ? (
                  <Chip dot tone="warn">
                    {netlifyWords(next)}
                  </Chip>
                ) : (
                  <Chip icon="branch">{branchOf(about)}</Chip>
                )}
              </div>
            </div>
          );
        }
        const chip = (
          <Chip dot tone={stageTone(about)}>
            {netlifyWords(about)}
          </Chip>
        );
        const shown = live(deploys);
        const site = shown && (
          <div className="kd-on-head kd-on-last">
            <Icon name="globe" size={16} />
            <span className="kd-w-caption kd-on-clip">
              {`Live since ${since(shown.liveMs ?? 0, now, time, calendar.locale)}: ${titleOf(shown)}`}
            </span>
          </div>
        );
        const steps = busy(about) || about.stage === "ready";
        const rest = left(about, deploys, now);
        const story = busy(about)
          ? `${about.stage === "waiting" ? "Queued" : "Started"} ${ago(whenMs(about), now)}${rest ? `, ${rest}` : ""}`
          : `${netlifyWords(about)} ${ago(whenMs(about), now)}`;
        const line = old ?? (size === "M" ? story : `${branchOf(about)}, ${story.charAt(0).toLowerCase()}${story.slice(1)}`);
        const said = `${titleOf(about)}. ${line}. Open it`;
        if (size === "M") {
          return (
            <div className="kd-on" data-size="M">
              {head(chip)}
              <button type="button" className="kd-on-build" title="Open it" aria-label={said} disabled={to === null} onClick={open}>
                <span className="kd-w-title kd-on-clip" dir="auto">{titleOf(about)}</span>
                <span className="kd-w-label kd-on-clip">{line}</span>
              </button>
              {steps ? (
                <div className="kd-on-last">
                  <Progress deploy={about} />
                </div>
              ) : (
                site
              )}
            </div>
          );
        }
        return (
          <div className="kd-on" data-size="L" data-gap="12">
            {head(chip)}
            <div className="kd-on-about">
              <button type="button" className="kd-on-build" title="Open it" aria-label={said} disabled={to === null} onClick={open}>
                <span className="kd-w-display-s kd-on-ink kd-on-clip" dir="auto">{titleOf(about)}</span>
                <span className="kd-w-label kd-on-clip">{line}</span>
              </button>
              {steps && <Progress deploy={about} />}
            </div>
            <div className="kd-on-deploys" data-far="">
              {deploys
                .filter((one) => one !== about)
                .slice(0, 3)
                .map((deploy) => {
                  const when = ago(whenMs(deploy), now);
                  const word = deploy.stage === "ready" ? null : netlifyWords(deploy);
                  const of = deploy.production ? null : `Preview of ${branchOf(deploy)}`;
                  return (
                    <DeployRow
                      key={deploy.id}
                      core={core}
                      deploy={deploy}
                      title={titleOf(deploy)}
                      text={[of, word, when].filter(Boolean).join(", ")}
                      told={word !== null}
                    />
                  );
                })}
            </div>
            {site}
          </div>
        );
      }}
    </DeployFrame>
  );
}

/** Netlify deploys (Figma 81:3429): a site's latest deploys, after a sign-in in the browser. */
export function NetlifyWidget(props: DeployFaceProps<NetlifyCore>) {
  return (
    <WithAccount
      core={props.core}
      look={NETLIFY}
      size={props.size}
      words={{
        head: ["Netlify", "Netlify deploys"],
        short: "Connect Netlify to see your deploys.",
        long: "Sign in once in your browser to see how a site's latest deploy went. The sign-in stays on this PC.",
      }}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithAccount>
  );
}
