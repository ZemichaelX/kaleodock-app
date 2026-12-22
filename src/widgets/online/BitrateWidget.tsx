import { curvePath } from "./StarsWidget";
import { Figure, Stat, doing, mbps, useObs, without } from "./obs";
import type { ObsWidgetProps } from "./obs";
import { Chip, Head, Quiet } from "./parts";
import { OBS, WithObs } from "./WithObs";

/** A steady stream should look steady: the chart spans a tenth of the bitrate at least. */
const LEAST = 0.1;

function Chart({ curve, width, height, words }: { curve: number[]; width: number; height: number; words: string }) {
  const { line, area } = curvePath(curve, width, height, Math.max(...curve, 1) * LEAST);
  return (
    <svg
      className="kd-on-curve"
      width={width}
      height={height}
      viewBox={`0 0 ${String(width)} ${String(height)}`}
      role="img"
      aria-label={words}
    >
      <path className="kd-on-curve-area" d={area} />
      <path className="kd-on-curve-line" d={line} />
    </svg>
  );
}

function Face({ size, calendar, core, openAccount }: ObsWidgetProps & { openAccount: () => void }) {
  const reading = useObs(core);
  const status = reading?.value;
  const stream = status?.stream;
  const label = size === "L" && stream ? "Bitrate, last 10 minutes" : "Bitrate";
  const heading = (children?: React.ReactNode) => (
    <Head mark={OBS.bitrate.logo(16)} label={label} opens="Your OBS setup" onOpen={openAccount}>
      {children}
    </Head>
  );
  if (!status || !stream) {
    return (
      <Quiet size={size} head={heading()}>
        {without(reading, "Not live. The bitrate shows when your stream starts.")}
      </Quiet>
    );
  }
  const number = new Intl.NumberFormat(calendar.locale);
  const { word, tone } = doing(stream, "Stable");
  const target = status.targetKbps;

  if (size === "S") {
    return (
      <div className="kd-on" data-size="S">
        {heading()}
        <Figure value={mbps(stream.kbps, calendar.locale)} unit="Mbps" />
        <div className="kd-on-meter kd-on-last">
          {target !== null && (
            <span className="kd-on-gauge">
              <span style={{ width: `${String(Math.min(100, (stream.kbps / target) * 100))}%` }} />
            </span>
          )}
          <span className="kd-w-label kd-on-clip">
            {tone !== "up" ? word : target !== null ? `Target ${mbps(target, calendar.locale)}` : (status.video ?? word)}
          </span>
        </div>
      </div>
    );
  }
  const chip = (
    <Chip dot tone={tone}>
      {word}
    </Chip>
  );
  const words = `${number.format(stream.kbps)} kbps now`;
  if (size === "M") {
    return (
      <div className="kd-on" data-size="M">
        {heading(chip)}
        <div className="kd-on-bitrate-m">
          {/* Beside the chart there is room for five figures. */}
          {stream.kbps < 100_000 ? (
            <Figure value={number.format(stream.kbps)} unit="kbps" />
          ) : (
            <Figure value={mbps(stream.kbps, calendar.locale)} unit="Mbps" />
          )}
          <Chart curve={stream.curve} width={170} height={40} words={words} />
        </div>
        <div className="kd-on-foot kd-on-last">
          <span className="kd-w-label kd-on-clip">
            {target !== null ? `Target ${number.format(target)} kbps` : (status.scene ?? "")}
          </span>
          <span className="kd-w-label kd-on-stay">{status.video ?? ""}</span>
        </div>
      </div>
    );
  }
  return (
    <div className="kd-on" data-size="L">
      {heading(chip)}
      <div className="kd-on-stack">
        <Figure value={number.format(stream.kbps)} unit="kbps" big />
        {stream.curve.length > 1 ? (
          <Chart curve={stream.curve} width={310} height={72} words={words} />
        ) : (
          <span className="kd-w-caption kd-on-soon">The chart fills in while you stream.</span>
        )}
        <div className="kd-on-stats">
          <Stat label="Target" value={target !== null ? number.format(target) : "Not set"} />
          <Stat label="Encoder" value={status.encoder ?? "Other"} />
          <Stat label="Output" value={status.video ?? "Other"} />
        </div>
      </div>
    </div>
  );
}

/** Bitrate (Figma 251:21058): what the stream sends now, and over 10 minutes. */
export function BitrateWidget(props: ObsWidgetProps) {
  return (
    <WithObs
      core={props.core}
      size={props.size}
      look={OBS.bitrate}
      words={{ head: ["Bitrate", props.size === "L" ? "Bitrate, last 10 minutes" : "Bitrate"], short: "Set up OBS to see your bitrate." }}
      takeKeyboard={props.takeKeyboard}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithObs>
  );
}
