import type { WidgetSize } from "../../ipc/bindings";
import type { Devices, Level, LocalCore, SoundOutput, Sounds } from "./core";
import { useDevices } from "./devices";
import { Glyph } from "./Glyph";
import { Chip, ChipButton, Head, Slider } from "./parts";
import { mainOutput, nextOutput, outputIcon, outputWords, REFUSED, useSounds, useVolume, volumeIcon, volumeText } from "./sound";

interface OutputWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "volume" | "readSounds" | "setOutput" | "readDevices">;
  /** For tests and the design shots. */
  sounds?: Sounds;
  devices?: Devices;
  level?: Level;
}

const count = (many: number) => (many === 1 ? "1 output" : `${String(many)} outputs`);

/** The device in use stays in sight in a list that scrolls; the page itself must not move. */
const intoView = (row: HTMLElement | null) => {
  const list = row?.parentElement;
  if (!row || !list) return;
  const [one, all] = [row.getBoundingClientRect(), list.getBoundingClientRect()];
  if (one.bottom > all.bottom) list.scrollTop += one.bottom - all.bottom;
  else if (one.top < all.top) list.scrollTop -= all.top - one.top;
};

/**
 * Audio output (Figma 192:2404): where the PC's sound goes. S goes round
 * the devices, M and L list them, and L has the volume. The battery is the
 * one Bluetooth headphones tell Windows.
 */
export function OutputWidget({ size, core, sounds: fixed, devices: fixedDevices, level: fixedLevel }: OutputWidgetProps) {
  const { sounds, switchTo, refused } = useSounds(core, false, fixed);
  const wireless = sounds?.outputs.some(({ by }) => by === "bluetooth") ?? false;
  const devices = useDevices(wireless ? core : {}, fixedDevices)?.devices;
  const { level, set } = useVolume(size === "L" ? core : {}, fixedLevel);
  const title = size === "S" ? "Output" : "Sound output";
  const main = mainOutput(sounds);

  if (!sounds || !main) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="headphones" title={title} />
        {sounds ? <span className="kd-w-label kl-say">No speakers or headphones are plugged in.</span> : null}
      </div>
    );
  }

  const { outputs } = sounds;
  const words = (output: SoundOutput, end = "") => {
    const { by, battery } = outputWords(output, devices);
    return battery === null ? by : `${by}, ${String(battery)}%${end}`;
  };

  if (size === "S") {
    const next = nextOutput(sounds);
    return (
      <div className="kl" data-size="S">
        <Head icon={outputIcon(main)} title={title} />
        <span className="kl-stack kl-place">
          <span className="kd-w-display-s kl-two-high">{main.name}</span>
          <span className="kd-w-label kl-cut" role="status">
            {refused ? REFUSED : words(main, " battery")}
          </span>
        </span>
        <span className="kl-foot">
          {next ? (
            <ChipButton
              icon="exchange"
              label={`${count(outputs.length)}. Switch to ${next.name}`}
              onClick={() => {
                switchTo(next);
              }}
            >
              {count(outputs.length)}
            </ChipButton>
          ) : (
            <Chip>{count(outputs.length)}</Chip>
          )}
        </span>
      </div>
    );
  }

  const row = (output: SoundOutput) => (
    <button
      key={output.id}
      ref={output.main ? intoView : null}
      type="button"
      role="radio"
      className="kl-plain kl-out"
      data-size={size}
      aria-checked={output.main}
      aria-label={[output.name, words(output)].filter(Boolean).join(", ")}
      onClick={() => {
        if (!output.main) switchTo(output);
      }}
    >
      <Glyph name={outputIcon(output)} />
      <span className="kl-out-name">
        <span className="kd-w-title kl-cut">{output.name}</span>
        <span className="kd-w-caption kl-cut">{words(output)}</span>
      </span>
      <span className="kl-radio" aria-hidden="true" />
    </button>
  );
  const list = (
    <span className="kl-outs" data-size={size} role="radiogroup" aria-label="Sound output">
      {outputs.map(row)}
    </span>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon={outputIcon(main)} title={title}>
          <span className="kd-w-label" role="status">
            {refused ? REFUSED : count(outputs.length)}
          </span>
        </Head>
        {list}
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <Head icon={outputIcon(main)} title={title}>
        {refused ? (
          <span className="kd-w-label" role="status">
            {REFUSED}
          </span>
        ) : (
          <Chip icon={outputIcon(main)} accent>
            <span className="kl-cut">{main.name}</span>
          </Chip>
        )}
      </Head>
      {list}
      {level ? (
        <span className="kl-foot kl-loudness kl-out-level">
          <Glyph name={volumeIcon(level)} />
          <Slider value={level.muted ? 0 : level.volume} label="Volume" onSet={set} />
          <span className="kd-w-label kl-digits kl-percent">{volumeText(level)}</span>
        </span>
      ) : null}
    </div>
  );
}
