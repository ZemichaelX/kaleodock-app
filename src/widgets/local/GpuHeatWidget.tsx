import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { drawn } from "./chart";
import type { Gpu, LocalCore } from "./core";
import { coolingOf, heatText, isHot, memoryText, memoryWord, useGpu } from "./gpu";
import { Bar, Chart, Chip, Head, Hero, Ring, Row, Well } from "./parts";
import { MINUTE } from "./when";

interface GpuHeatWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readGpu">;
  /** For tests and the design shots. */
  gpu?: { card: Gpu | null };
}

/** The bottom of the chart: about what a card has when it does nothing. */
const COOL = 30;
/** The top of it on a card that doesn't say where it slows down. */
const HOT = 90;

function why(gpu: { card: Gpu | null }): string {
  if (!gpu.card) return "Windows finds no graphics card in this PC.";
  if (gpu.card.resting) return "The graphics card is off to save power.";
  return "This graphics card doesn’t tell Windows its temperature.";
}

/**
 * GPU temperature (Figma 247:19994): how hot the graphics card is against
 * the point where it slows itself down. Windows knows no hot spot, so its
 * place shows the fan, or the power on a card without one.
 */
export function GpuHeatWidget({ size, calendar, core, gpu: fixed }: GpuHeatWidgetProps) {
  const gpu = useGpu(core, false, fixed);
  const card = gpu?.card;
  const { locale } = calendar;
  const title = size === "S" ? "GPU" : "GPU temperature";

  if (typeof card?.heat !== "number") {
    return (
      <div className="kl" data-size={size}>
        <Head icon="temperature" title={title} />
        {gpu ? <span className="kd-w-label kl-say">{why(gpu)}</span> : null}
      </div>
    );
  }

  const { heat, limit } = card;
  const share = heat / (limit ?? 100);
  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="temperature" title={title} />
        <Hero figure={String(heat)} words="°C" />
        <span className="kl-foot kl-stack kl-fill">
          {limit === null ? null : <Bar share={share} />}
          <span className="kd-w-label">{limit === null ? `Load ${String(card.load)}%` : isHot(card) ? `At its limit, ${heatText(limit)}` : `Limit ${heatText(limit)}`}</span>
        </span>
      </div>
    );
  }

  const cooling = coolingOf(locale, card);
  const load = `${String(card.load)}%`;
  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="temperature" title={title} />
        <span className="kl-body kl-middle">
          <span className="kl-beside">
            <Ring px={88} stroke={8} share={share}>
              <span className="kl-ring-value" data-long={heat >= 100 ? "" : undefined}>
                {heatText(heat)}
              </span>
              {limit === null ? null : <span className="kd-w-caption">{`of ${heatText(limit)}`}</span>}
            </Ring>
            <span className="kl-stack kl-gap-8 kl-grow">
              <Row word={cooling.word} value={`${cooling.figure} ${cooling.unit}`.trim()} hint={cooling.hint} />
              <Row word="Load" value={load} />
              <Row word={memoryWord(card)} value={memoryText(locale, card)} />
            </span>
          </span>
        </span>
      </div>
    );
  }

  const low = Math.min(COOL, ...card.heats.map(({ value }) => value));
  const high = Math.max(limit ?? HOT, ...card.heats.map(({ value }) => value));
  return (
    <div className="kl" data-size="L">
      <Head icon="temperature" title={title}>
        {limit === null ? null : <Chip state={isHot(card) ? "warn" : "ok"}>{isHot(card) ? "Hot" : "Normal"}</Chip>}
      </Head>
      <span className="kl-body">
        <Hero figure={String(heat)} words="°C" look="display-xl" />
        <Chart {...drawn(card.heats, 10 * MINUTE, low, high, 64)} height={64} from="10 min ago" />
        <span className="kl-figures">
          {[
            { word: cooling.unit === "" ? cooling.word : `${cooling.word}, ${cooling.unit}`, figure: cooling.figure, hint: cooling.hint },
            { word: "Load", figure: load, hint: undefined },
            { word: "Limit", figure: heatText(limit), hint: "Where the card starts to run slower" },
          ].map(({ word, figure, hint }) => (
            <Well key={word}>
              <span className="kd-w-label" title={hint}>
                {word}
              </span>
              <span className="kd-w-display-s kl-digits">{figure}</span>
            </Well>
          ))}
        </span>
      </span>
      {isHot(card) ? <span className="kl-foot kd-w-label kl-say">The card runs slower to cool down.</span> : null}
    </div>
  );
}
