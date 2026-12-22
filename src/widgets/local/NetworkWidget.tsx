import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Link, LocalCore, Speed } from "./core";
import type { GlyphName } from "./Glyph";
import { Glyph } from "./Glyph";
import { agreedText, signalIcon, signalWord, speedNow, speedParts, speedText, traced, usedText, useLinks, useRouter } from "./network";
import { Chip, Head, Hero, TextButton, Well } from "./parts";
import { useTick } from "./ticker";
import { midnight } from "./when";

interface NetworkWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readNetwork" | "readRouter" | "openSettings">;
  /** For tests and the design shots. */
  links?: readonly Link[];
  router?: { ms: number | null };
  now?: number;
}

export const linkIcon = (link: Link | undefined): GlyphName => (link && !link.wireless ? "router" : "wifi");

/** The last minute: down in the accent, up in ink where there is room for both. */
function Trace({ trace, height, both }: { trace: readonly Speed[]; height: number; both?: boolean }) {
  const { down, area, up } = traced(trace, height, both ?? false);
  return (
    <span className="kl-stack kl-trace">
      <svg className="kd-spark" viewBox={`0 0 100 ${String(height)}`} preserveAspectRatio="none" height={height} aria-hidden="true">
        <path d={area} className="kd-spark-area" />
        {up === "" ? null : <path d={up} className="kl-trace-up" vectorEffect="non-scaling-stroke" />}
        <path d={down} className="kd-spark-line" vectorEffect="non-scaling-stroke" />
      </svg>
      <span className="kl-between kl-fill kd-w-caption">
        <span>1 min ago</span>
        <span>Now</span>
      </span>
    </span>
  );
}

/**
 * Network speed (Figma 106:2100): the traffic of the connection the
 * internet goes over, whatever on the PC causes it. L adds how fast the
 * router answers, Wi-Fi's signal and what was used today, which Windows
 * counts by itself.
 */
export function NetworkWidget({ size, calendar, core, links: fixed, router: fixedRouter, now: fixedNow }: NetworkWidgetProps) {
  const large = size === "L";
  const today = midnight(useTick("minute", fixedNow));
  const links = useLinks(core, large ? today : null, fixed);
  const router = useRouter(core, large, fixedRouter);
  const { locale } = calendar;
  const link = links?.find(({ main }) => main) ?? links?.[0];

  if (!link) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="wifi" title="Network" />
        {links ? (
          <>
            <span className="kd-w-label kl-say">This PC isn’t connected to a network.</span>
            <span className="kl-foot">
              <TextButton
                onClick={() => {
                  core.openSettings?.("wifi");
                }}
              >
                Networks
              </TextButton>
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const { down, up } = speedNow(link);
  const fast = speedParts(locale, down);
  const slow = speedParts(locale, up);

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon={linkIcon(link)} title="Network" />
        <span className="kl-stack kl-gap-8">
          <Hero figure={fast.figure} words={fast.unit} />
          <span className="kd-w-label">down</span>
        </span>
        <span className="kl-foot kl-title kd-w-label kl-ink">
          <Glyph name="upload" />
          <span>{`${speedText(locale, up)} up`}</span>
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon={linkIcon(link)} title={link.name || "Network"} />
        <span className="kl-speed-m">
          <span className="kl-stack">
            <span className="kl-speed" aria-label={`Down ${speedText(locale, down)}`} role="img">
              <Glyph name="download" />
              <span className="kd-w-display-l kl-digits">{fast.figure}</span>
              <span className="kd-w-label">{fast.unit}</span>
            </span>
            <span className="kl-speed" aria-label={`Up ${speedText(locale, up)}`} role="img">
              <Glyph name="upload" />
              <span className="kd-w-title kl-digits">{slow.figure}</span>
              <span className="kd-w-label">{slow.unit}</span>
            </span>
          </span>
          <Trace trace={link.trace} height={84} />
        </span>
      </div>
    );
  }

  const facts = [
    { word: "Router", figure: router },
    link.wireless ? { word: "Signal", figure: signalWord(link.bars) } : { word: "Cable", figure: agreedText(locale, link.most) },
    { word: "Used today", figure: usedText(locale, link.used) },
  ];
  return (
    <div className="kl" data-size="L">
      <Head icon={link.wireless ? signalIcon(link.bars) : "router"} title={`${link.wireless ? "Wi-Fi" : "Ethernet"}${link.name === "" ? "" : `, ${link.name}`}`}>
        <Chip state={link.internet ? "ok" : "warn"}>{link.internet ? "Online" : "No internet"}</Chip>
      </Head>
      <span className="kl-body">
        <span className="kl-speed-wells">
          {(
            [
              ["download", "Down", down],
              ["upload", "Up", up],
            ] as const
          ).map(([icon, word, bits]) => (
            <Well key={word}>
              <span className="kl-title kd-w-label">
                <Glyph name={icon} />
                <span>{word}</span>
              </span>
              <span className="kd-w-display-s kl-digits">{speedText(locale, bits)}</span>
            </Well>
          ))}
        </span>
        <Trace trace={link.trace} height={72} both />
      </span>
      <span className="kl-foot kl-thirds">
        {facts.map(({ word, figure }) => (
          <span key={word} className="kl-stack kl-gap-0">
            <span className="kd-w-label">{word}</span>
            <span className="kd-w-title kl-digits">{figure}</span>
          </span>
        ))}
      </span>
    </div>
  );
}
