import type { WidgetSize } from "../../ipc/bindings";
import type { Devices, LocalCore } from "./core";
import type { Pad } from "./devices";
import { leftWords, padsOf, useDevices } from "./devices";
import { useRadios } from "./network";
import { Bar, Chip, Head, Hero, Ring, TextButton } from "./parts";

interface ControllerWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "readDevices" | "readRadios" | "openSettings">;
  /** For tests and the design shots. */
  devices?: Devices;
}

function sayOf({ by, share, low, minutes }: Pad): string {
  if (share === null) return by === "On a cable" ? "Powered by the cable" : "Battery not shared";
  if (minutes !== null) return `About ${leftWords(minutes)} left`;
  return low ? "Charge it soon" : "of battery left";
}

/** The ring's figure: a percentage, or the word that is all Windows knows. */
function PadRing({ pad, px, stroke }: { pad: Pad; px: number; stroke: number }) {
  return (
    <Ring px={px} stroke={stroke} share={pad.share ?? 0}>
      <span className="kl-ring-value" data-big={px > 100 ? "" : undefined} data-long={px < 100 && pad.figure.length > 4 ? "" : undefined}>
        {pad.figure}
      </span>
      {pad.minutes === null ? null : <span className="kd-w-caption">{px < 100 && pad.minutes < 60 ? leftWords(pad.minutes) : `about ${leftWords(pad.minutes)}`}</span>}
    </Ring>
  );
}

/**
 * Controller battery (Figma 248:20099). A Bluetooth controller tells
 * Windows a percentage; an Xbox one on its own wireless adapter only how
 * full it roughly is, so that shows as a word.
 */
export function ControllerWidget({ size, core, devices: fixed }: ControllerWidgetProps) {
  const read = useDevices(core, fixed);
  const pads = read ? padsOf(read) : [];
  const main = pads[0];
  // An Xbox one has a wireless adapter of its own, so it works without Bluetooth: only the button goes.
  const [radios] = useRadios(main || fixed ? {} : core, undefined);

  if (!main) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="gamepad" title="Controller" />
        {read ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "Turn on a wireless controller." : "Turn on a wireless controller to see its battery."}</span>
            {radios?.bluetooth === null ? null : (
              <span className="kl-foot">
                <TextButton
                  onClick={() => {
                    core.openSettings?.("bluetooth");
                  }}
                >
                  Bluetooth
                </TextButton>
              </span>
            )}
          </>
        ) : null}
      </div>
    );
  }

  if (size === "S") {
    const percent = main.figure.endsWith("%");
    return (
      <div className="kl" data-size="S">
        <Head icon="gamepad" title={pads.length > 1 ? main.name : "Controller"} />
        <Hero figure={percent ? main.figure.slice(0, -1) : main.figure} words={percent ? "%" : ""} />
        <span className="kl-foot kl-stack">
          {main.share === null ? null : <Bar share={main.share} />}
          <span className="kd-w-label">{sayOf(main)}</span>
        </span>
      </div>
    );
  }

  const about = (
    <>
      <span className="kd-w-title kl-cut kl-most">{main.name}</span>
      <span className="kd-w-label">{main.by === "On a cable" ? main.by : `${main.by}, connected`}</span>
    </>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="gamepad" title="Controller" />
        <span className="kl-body kl-middle">
          <span className="kl-beside">
            <PadRing pad={main} px={88} stroke={8} />
            <span className="kl-stack">
              {about}
              {main.low ? (
                <span className="kl-pad-chip">
                  <Chip state="low">Low battery</Chip>
                </span>
              ) : null}
            </span>
          </span>
        </span>
      </div>
    );
  }

  const low = pads.filter((pad) => pad.low);
  return (
    <div className="kl" data-size="L">
      <Head icon="gamepad" title="Controllers">
        <Chip>{`${String(pads.length)} connected`}</Chip>
      </Head>
      <span className="kl-body">
        <span className="kl-beside">
          <PadRing pad={main} px={120} stroke={10} />
          <span className="kl-stack">{about}</span>
        </span>
        {pads.length > 1 ? (
          <span className="kl-pads">
            {pads.slice(0, 5).map((pad) => (
              <span key={pad.key} className="kl-pad kd-w-label">
                <span className="kl-ink kl-cut">{pad.name}</span>
                <Bar share={pad.share ?? 0} />
                <span className="kl-digits">{pad.figure}</span>
              </span>
            ))}
          </span>
        ) : null}
      </span>
      <span className="kl-foot kd-w-label kl-say">{low[0] ? `${low.length === 1 ? `${low[0].name} is` : `${String(low.length)} controllers are`} low. Charge before you play.` : main.minutes === null && main.share !== null ? "" : sayOf(main)}</span>
    </div>
  );
}
