import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Link, LocalCore, Speed } from "./core";
import type { GlyphName } from "./Glyph";
import { Glyph } from "./Glyph";
import { agreedText, signalIcon, signalWord, speedNow, speedParts, speedText, traced, usedText, useLinks, useRouter } from "./network";
import { Chart, Chip, Head, Hero, TextButton, Well } from "./parts";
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

/** The Control Center's words for the same network (src/control/text.ts). */
const OVER: Readonly<Record<Link["over"], { name: string; icon: GlyphName }>> = {
  wifi: { name: "Wi-Fi", icon: "wifi" },
  cable: { name: "Ethernet", icon: "router" },
  cellular: { name: "Cellular", icon: "globe" },
  other: { name: "Internet", icon: "globe" },
};

/** The last minute: down in the accent, up in ink where there is room for both. */
function Trace({ trace, height, both }: { trace: readonly Speed[]; height: number; both?: boolean }) {
  const { down, area, up } = traced(trace, height, both ?? false);
  return <Chart line={down} area={area} second={up} height={height} from="1 min ago" />;
}

/**
 * Network speed (Figma 106:2100): the traffic of the connection the
 * internet goes over, whatever on the PC causes it. L adds how fast the
 * router answers, the signal or the cable's speed, and what was used today,
 * which Windows counts by itself. A fact the connection doesn't have is
 * left out: a phone network has no router of the user's.
 */
export function NetworkWidget({ size, calendar, core, links: fixed, router: fixedRouter, now: fixedNow }: NetworkWidgetProps) {
  const large = size === "L";
  const today = midnight(useTick("minute", fixedNow));
  const links = useLinks(core, large ? today : null, fixed);
  const link = links?.find(({ main }) => main) ?? links?.[0];
  const routed = link?.over === "wifi" || link?.over === "cable";
  const router = useRouter(core, large && routed, fixedRouter);
  const { locale } = calendar;

  if (!link) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="wifi" title="Network" />
        {links ? (
          <>
            <span className="kd-w-label kl-say">This PC is offline.</span>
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
        <Head icon={OVER[link.over].icon} title="Network" />
        <span className="kl-stack kl-gap-8">
          <Hero figure={fast.figure} words={fast.unit} />
          <span className="kd-w-label">down</span>
        </span>
        <span className="kl-foot kl-title kd-w-label kl-ink kl-up">
          <Glyph name="upload" />
          <span>{`${speedText(locale, up)} up`}</span>
        </span>
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon={OVER[link.over].icon} title={link.name || "Network"} />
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
          <Trace trace={link.trace} height={81} />
        </span>
      </div>
    );
  }

  const facts = [
    ...(routed ? [{ word: "Router", figure: router }] : []),
    ...(link.over === "wifi" || link.over === "cellular" ? [{ word: "Signal", figure: signalWord(link.bars) }] : []),
    // Ethernet that is only software (a VPN's adapter) is no cable.
    ...(link.over === "cable" && link.most > 0 ? [{ word: "Cable", figure: agreedText(locale, link.most) }] : []),
    { word: "Used today", figure: usedText(locale, link.used) },
  ];
  return (
    <div className="kl" data-size="L">
      <Head icon={link.over === "wifi" ? signalIcon(link.bars) : OVER[link.over].icon} title={`${OVER[link.over].name}${link.name === "" ? "" : `, ${link.name}`}`}>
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
