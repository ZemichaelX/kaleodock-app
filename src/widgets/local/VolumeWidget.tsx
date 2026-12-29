import type { WidgetSize } from "../../ipc/bindings";
import type { Level, LocalCore, MixerApp, Sounds } from "./core";
import { Glyph } from "./Glyph";
import { Chip, GlyphButton, Head, Slider, Well } from "./parts";
import { mainOutput, outputIcon, useSounds, turned, useVolume, volumeIcon, volumeText } from "./sound";

interface VolumeWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "volume" | "readSounds" | "setAppVolume" | "setOutput">;
  /** For tests and the design shots. */
  level?: Level;
  sounds?: Sounds;
}

function AppRow({ app, onSet }: { app: MixerApp; onSet: (percent: number) => void }) {
  return (
    <Well className="kl-mix">
      <span className="kl-title kd-w-label kl-ink">
        {app.icon ? <img className="kl-app-icon" src={app.icon} alt="" width={20} height={20} /> : <Glyph name={app.id === 0 ? "volume-low" : "volume-medium"} size={16} />}
        <span dir="auto">{app.name}</span>
      </span>
      <Slider value={app.percent} label={`Volume, ${app.name}`} onSet={onSet} />
      <span className="kd-w-label kl-digits kl-percent">{`${String(app.percent)}%`}</span>
    </Well>
  );
}

/**
 * Volume (Figma 192:1668): the PC's volume and where it goes; L adds every
 * app in Windows' own volume mixer. The big figure mutes, as M's speaker.
 */
export function VolumeWidget({ size, core, level: fixedLevel, sounds: fixedSounds }: VolumeWidgetProps) {
  const { level, set, mute } = useVolume(core, fixedLevel);
  const { sounds, setApp } = useSounds(core, size === "L", fixedSounds);
  const output = mainOutput(sounds);
  const title = size === "L" ? "Volume mixer" : "Volume";

  if (!level) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="volume-off" title={title} />
        {sounds?.outputs.length === 0 ? <span className="kd-w-label kl-say">No speakers or headphones are plugged in.</span> : null}
      </div>
    );
  }

  const speaker = level.muted ? "Unmute the PC" : "Mute the PC";
  const flip = () => {
    mute(!level.muted);
  };
  const figure = (type: string) => (
    <button
      type="button"
      className="kl-plain kl-loud"
      data-off={level.muted ? "" : undefined}
      aria-label={`${volumeText(level)}. ${speaker}`}
      onClick={flip}
      onWheel={({ deltaY }) => {
        if (deltaY !== 0) set(turned(level, deltaY < 0));
      }}
    >
      <span className={`${type} kl-digits`}>{volumeText(level)}</span>
    </button>
  );
  const slider = <Slider value={level.muted ? 0 : level.volume} label="Volume" onSet={set} />;

  if (size === "S") {
    return (
      <div className="kl kl-gap-8" data-size="S">
        <Head icon={volumeIcon(level)} title={title} />
        {figure("kd-w-display-l")}
        <span className="kl-foot kl-stack kl-gap-8 kl-place">
          {slider}
          {output ? <span className="kd-w-label kl-cut" dir="auto">{output.name}</span> : null}
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl kl-gap-8" data-size="M">
        <Head icon={volumeIcon(level)} title={title}>
          {output ? <span className="kd-w-label kl-cut kl-goes-to" dir="auto">{output.name}</span> : null}
        </Head>
        {figure("kd-w-display-l")}
        <span className="kl-foot kl-loudness">
          <GlyphButton icon={volumeIcon(level)} label={speaker} onClick={flip} />
          {slider}
        </span>
      </div>
    );
  }

  const apps = sounds?.apps ?? [];
  return (
    <div className="kl" data-size="L">
      <Head icon={volumeIcon(level)} title={title}>
        {output ? <Chip icon={outputIcon(output)}><span className="kl-cut" dir="auto">{output.name}</span></Chip> : null}
      </Head>
      <span className="kl-loudness">
        {figure("kd-w-display-xl")}
        {slider}
      </span>
      <span className="kl-stack kl-gap-8 kl-mixer">
        {apps.map((app) => (
          <AppRow
            key={app.id}
            app={app}
            onSet={(percent) => {
              setApp(app.id, percent);
            }}
          />
        ))}
      </span>
    </div>
  );
}
