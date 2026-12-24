import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { drawn } from "./chart";
import type { Gpu, LocalCore } from "./core";
import { POWER_HINT, clockText, heatText, isHot, memoryText, memoryWord, useGpu } from "./gpu";
import { Bar, Chart, Chip, Head, Hero, Ring, Row, Well } from "./parts";
import { megaText } from "./sizes";
import { MINUTE } from "./when";

interface GpuWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readGpu">;
  /** For tests and the design shots. */
  gpu?: { card: Gpu | null };
}

/**
 * GPU (Figma 210:638): the graphics card's load, its memory and how hot it
 * is. L adds the last minute, its power and the apps that use it most.
 */
export function GpuWidget({ size, calendar, core, gpu: fixed }: GpuWidgetProps) {
  const gpu = useGpu(core, size === "L", fixed);
  const card = gpu?.card;
  const { locale } = calendar;

  if (!card) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="cpu" title="GPU" />
        {gpu ? <span className="kd-w-label kl-say">Windows finds no graphics card in this PC.</span> : null}
      </div>
    );
  }

  const load = `${String(card.load)}%`;
  const memory = memoryWord(card);

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="cpu" title="GPU" />
        {/* "100% 105°C" is wider than the widget at the usual size. */}
        <Hero figure={load} words={card.heat === null ? "" : heatText(card.heat)} tight={card.load === 100 && (card.heat ?? 0) >= 100} />
        <span className="kl-foot kl-stack kl-fill">
          <Bar share={card.memoryMb === 0 ? 0 : card.usedMb / card.memoryMb} />
          <span className="kd-w-label">{card.shared ? memoryText(locale, card) : `${memory} ${memoryText(locale, card)}`}</span>
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="cpu" title="GPU" />
        <span className="kl-body kl-middle">
          <span className="kl-beside">
            <Ring px={88} stroke={8} share={card.load / 100}>
              <span className="kl-ring-value">{load}</span>
              <span className="kd-w-caption">load</span>
            </Ring>
            <span className="kl-stack kl-gap-8 kl-grow">
              {card.name === "" ? null : <span className="kd-w-label kl-cut kl-most">{card.name}</span>}
              <Row word="Temperature" value={card.resting ? "Resting" : heatText(card.heat)} />
              <Row word={memory} value={memoryText(locale, card)} />
              <Row word="Clock" value={card.resting ? "Resting" : clockText(locale, card.mhz)} />
            </span>
          </span>
        </span>
      </div>
    );
  }

  const figures = [
    { word: "Temp", figure: heatText(card.heat) },
    { word: memory, figure: megaText(locale, card.usedMb) },
    { word: "Power", figure: card.power === null ? "–" : `${String(card.power)}%`, hint: POWER_HINT },
  ];
  return (
    <div className="kl" data-size="L">
      <Head icon="cpu" title={card.name || "GPU"}>
        {card.resting ? <Chip>Resting</Chip> : card.heat === null || card.limit === null ? null : <Chip state={isHot(card) ? "warn" : "ok"}>{isHot(card) ? "Hot" : "Normal"}</Chip>}
      </Head>
      <span className="kl-body">
        <span className="kl-time kl-gap-8">
          <span className="kd-w-display-xl kl-digits">{load}</span>
          <span className="kd-w-label">load, last minute</span>
        </span>
        <Chart {...drawn(card.loads, MINUTE, 0, 100, 48)} height={48} />
        <span className="kl-figures">
          {figures.map(({ word, figure, hint }) => (
            <Well key={word}>
              <span className="kd-w-label" title={hint}>
                {word}
              </span>
              <span className="kd-w-display-s kl-digits">{figure}</span>
            </Well>
          ))}
        </span>
        {card.apps.length === 0 ? (
          <span className="kd-w-label">No app is using it now.</span>
        ) : (
          <span className="kl-stack">
            {card.apps.map((app) => (
              <span key={app.name} className="kl-gpu-app kd-w-label">
                <span className="kl-title">
                  {app.icon === null ? null : <img src={app.icon} alt="" width={18} height={18} />}
                  <span className="kl-ink kl-cut">{app.name}</span>
                </span>
                <Bar share={app.load / 100} />
                <span className="kl-digits">{`${String(app.load)}%`}</span>
              </span>
            ))}
          </span>
        )}
      </span>
    </div>
  );
}
