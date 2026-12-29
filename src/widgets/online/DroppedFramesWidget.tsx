import type { ObsStream } from "../../ipc/bindings";
import { Icon } from "../../design/Icon";
import { Figure, Stat, doing, share, useObs, without } from "./obs";
import type { ObsWidgetProps } from "./obs";
import { Chip, Head, Quiet } from "./parts";
import { OBS, WithObs } from "./WithObs";

const BARS = 56;
const LOW = 3;

/** A bar for each of the last 30 minutes; one that lost a hundredth of its frames stands out. */
function Drops({ stream, words }: { stream: ObsStream; words: string }) {
  const most = Math.max(1, ...stream.drops);
  const bad = Math.max(1, stream.fps * 60 * 0.01);
  return (
    <div className="kd-on-drops" role="img" aria-label={words}>
      {stream.drops.map((count, at) => (
        <span
          key={at}
          data-bad={count >= bad ? "" : undefined}
          style={{ height: LOW + Math.round((count / most) * (BARS - LOW)) }}
        />
      ))}
    </div>
  );
}

function Face({ size, calendar, core, openAccount }: ObsWidgetProps & { openAccount: () => void }) {
  const reading = useObs(core);
  const stream = reading?.value?.stream;
  const heading = (children?: React.ReactNode) => (
    <Head
      mark={OBS.dropped.logo(16)}
      label={size === "S" ? "Dropped" : "Dropped frames"}
      opens="Your OBS setup"
      onOpen={openAccount}
    >
      {children}
    </Head>
  );
  if (!stream) {
    return (
      <Quiet size={size} head={heading()}>
        {without(reading, "Not live. Drops are counted when your stream starts.")}
      </Quiet>
    );
  }
  const number = new Intl.NumberFormat(calendar.locale);
  const part = share(stream, calendar.locale);
  const { word, tone } = doing(stream, "Healthy");
  const of = `${number.format(stream.network)} of ${number.format(stream.frames)}`;

  if (size === "S") {
    return (
      <div className="kd-on" data-live="" data-size="S">
        {heading()}
        <Figure value={part} unit="%" />
        {/* S has room for 20 letters. */}
        <span className="kd-w-label kd-on-clip kd-on-last">{of.length > 13 ? of : `${of} frames`}</span>
      </div>
    );
  }
  const chip = (
    <Chip dot tone={tone}>
      {word}
    </Chip>
  );
  const stats = (
    <div className="kd-on-stats">
      <Stat label="Network" value={number.format(stream.network)} />
      <Stat label="Encoder" value={number.format(stream.encoder)} />
      <Stat label="Render" value={number.format(stream.render)} />
    </div>
  );
  if (size === "M") {
    return (
      <div className="kd-on" data-live="" data-size="M">
        {heading(chip)}
        {stats}
        <div className="kd-on-line kd-on-last">
          <Icon name="broadcast" size={16} />
          <span className="kd-w-caption kd-on-clip">{`${part}% dropped at ${number.format(stream.kbps)} kbps`}</span>
        </div>
      </div>
    );
  }
  return (
    <div className="kd-on" data-live="" data-size="L">
      {heading(chip)}
      <div className="kd-on-stack">
        <span className="kd-on-number">
          <Figure value={part} unit="%" big />
          <span className="kd-w-label">{`${of} frames this stream`}</span>
        </span>
        <div className="kd-on-runs">
          <span className="kd-w-label">Drops per minute, last 30</span>
          <Drops stream={stream} words={`${number.format(stream.drops.reduce((sum, count) => sum + count, 0))} drops in the last 30 minutes`} />
        </div>
        {stats}
      </div>
    </div>
  );
}

/** Dropped frames (Figma 251:21778): what the network, the encoder and the drawing lost. */
export function DroppedFramesWidget(props: ObsWidgetProps) {
  return (
    <WithObs
      core={props.core}
      size={props.size}
      look={OBS.dropped}
      words={{ head: ["Dropped", "Dropped frames"], short: "Set up OBS to see dropped frames." }}
      takeKeyboard={props.takeKeyboard}
    >
      {(openAccount) => <Face {...props} openAccount={openAccount} />}
    </WithObs>
  );
}
