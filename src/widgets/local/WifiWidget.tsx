import { useEffect, useState } from "react";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Link, LocalCore, Nearby, NearbyNetworks, Radios } from "./core";
import { Glyph } from "./Glyph";
import { percentIcon, signalIcon, signalWord, speedNow, speedText, useLinks, useRadios, useRouter } from "./network";
import { Chip, GlyphButton, Head, TextButton, Toggle, Trio, Well } from "./parts";
import { MINUTE } from "./when";

interface WifiWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readNetwork" | "readRouter" | "readRadios" | "setRadio" | "readNearby" | "joinNetwork" | "openSettings">;
  /** For tests and the design shots. */
  links?: readonly Link[];
  router?: { ms: number | null };
  radios?: Radios;
  nearby?: NearbyNetworks;
}

/** Windows looks around again when it is asked, and has what it found after this. */
const SCANNED = 4000;
/** Joining a network takes no longer; then it didn't work. */
const JOINED = 15_000;
/** The list goes away by itself: it is not read again, and gets old. */
const STALE = 5 * MINUTE;

const security = (secured: boolean | null) => (secured === null ? "" : secured ? ", secured" : ", open");

/** What a widget and its tile say of Wi-Fi in one line. */
export function wifiWords(radios: Radios | null, link: Link | undefined): string {
  const state = radios?.wifi ?? null;
  if (state === null) return "No Wi-Fi";
  if (state !== "on") return "Off";
  return link ? link.name || "Connected" : "Not connected";
}

/** The networks in reach, read when the user asks, and once more when Windows has looked around. */
function useNearby(core: WifiWidgetProps["core"], fixed: NearbyNetworks | undefined): [NearbyNetworks | null, () => void] {
  const [found, setFound] = useState<NearbyNetworks | null>(null);
  const [asked, setAsked] = useState(0);
  const { readNearby } = core;
  useEffect(() => {
    if (asked === 0 || !readNearby) return undefined;
    let gone = false;
    const read = () => {
      readNearby().then(
        (answer) => {
          if (!gone) setFound(answer);
        },
        () => undefined,
      );
    };
    read();
    const again = window.setTimeout(read, SCANNED);
    const over = window.setTimeout(() => {
      setFound(null);
    }, STALE);
    return () => {
      gone = true;
      window.clearTimeout(again);
      window.clearTimeout(over);
    };
  }, [asked, readNearby]);
  return [
    fixed ?? found,
    () => {
      setAsked((was) => was + 1);
    },
  ];
}

function Networks({ list, link, core }: { list: readonly Nearby[]; link: Link | undefined; core: WifiWidgetProps["core"] }) {
  const [joining, setJoining] = useState<string | null>(null);
  useEffect(() => {
    if (joining === null) return undefined;
    const over = window.setTimeout(() => {
      setJoining(null);
    }, JOINED);
    return () => {
      window.clearTimeout(over);
    };
  }, [joining]);
  const join = ({ name, profile }: Nearby) => {
    // One this PC never joined needs its password, which only Windows asks for.
    if (profile === "" || !core.joinNetwork) {
      core.openSettings?.("wifi");
      return;
    }
    setJoining(name);
    void core.joinNetwork(profile).then((asked) => {
      if (asked) return;
      setJoining(null);
      core.openSettings?.("wifi");
    });
  };
  return list.map((network) => (
    <button
      key={network.name}
      type="button"
      className="kl-plain kl-well kl-net"
      disabled={joining === network.name}
      onClick={() => {
        join(network);
      }}
    >
      <Glyph name={percentIcon(network.signal)} size={20} />
      <span className="kl-stack kl-gap-0">
        <span className="kd-w-title kl-cut">{network.name}</span>
        <span className="kd-w-caption">{joining === network.name && link?.name !== network.name ? "Connecting" : `${network.secured ? "Secured" : "Open"}${network.profile === "" ? "" : ", saved"}`}</span>
      </span>
      {network.secured ? <Glyph name="lock" /> : null}
    </button>
  ));
}

/**
 * Wi-Fi (Figma 210:2814): the network, its signal and the switch, which is
 * the Control Center's own. S and M open Windows' list of networks with a
 * press on the name. L lists them itself once the user asks: Windows keeps
 * the names of the networks nearby behind location access.
 */
export function WifiWidget({ size, calendar, core, links: fixed, router: fixedRouter, radios: fixedRadios, nearby: fixedNearby }: WifiWidgetProps) {
  const links = useLinks(core, null, fixed);
  const [radios, setRadio] = useRadios(core, fixedRadios);
  const link = links?.find(({ wireless }) => wireless);
  const router = useRouter(core, size !== "S" && link?.main === true, fixedRouter);
  const [nearby, look] = useNearby(core, size === "L" ? fixedNearby : undefined);
  const { locale } = calendar;
  const on = radios?.wifi === "on";
  const words = wifiWords(radios, link);

  const head = (
    <Head icon={on ? "wifi" : "wifi-off"} title="Wi-Fi" big>
      {radios?.wifi ? (
        <Toggle
          on={on}
          label="Wi-Fi"
          onChange={(wanted) => {
            setRadio("wifi", wanted);
          }}
        />
      ) : null}
    </Head>
  );

  if (!on) {
    const why =
      radios === null
        ? ""
        : radios.wifi === null
          ? "This PC has no Wi-Fi."
          : radios.wifi === "disabled"
            ? "Turned off by airplane mode or a switch on the PC."
            : size === "S"
              ? "Turn it on to connect."
              : "Turn it on to connect to a network.";
    return (
      <div className="kl" data-size={size}>
        {head}
        {why === "" ? null : (
          <span className="kl-stack">
            {radios?.wifi === null ? null : <span className="kd-w-display-s">Off</span>}
            <span className="kd-w-label kl-say">{why}</span>
          </span>
        )}
      </div>
    );
  }

  const choose = () => {
    core.openSettings?.("wifi");
  };
  const state = link ? `Connected${size === "S" ? "" : security(link.secured)}` : "Choose a network";

  if (size !== "L") {
    return (
      <div className="kl" data-size={size}>
        {head}
        <button type="button" className="kl-plain kl-net-now" aria-label={`${words}. Choose a network`} onClick={choose}>
          {size === "M" ? <Glyph name={link ? signalIcon(link.bars) : "wifi-no-internet"} size={20} /> : null}
          <span className="kl-stack kl-most">
            <span className="kd-w-display-s kl-cut kl-most">{words}</span>
            <span className="kd-w-label">{state}</span>
          </span>
        </button>
        {link && size === "S" ? (
          <span className="kl-foot kl-title kd-w-label kl-ink">
            <Glyph name={signalIcon(link.bars)} size={20} />
            <span>{`${signalWord(link.bars)} signal`}</span>
          </span>
        ) : null}
        {link && size === "M" ? (
          <span className="kl-net-facts">
            <Trio
              look="title"
              above
              items={[
                { word: "Down", figure: speedText(locale, speedNow(link).down) },
                { word: "Router", figure: router },
                { word: "Signal", figure: signalWord(link.bars) },
              ]}
            />
          </span>
        ) : null}
      </div>
    );
  }

  const others = nearby?.networks.filter(({ name, profile }) => name !== link?.name && (profile === "" || profile !== link?.name)) ?? [];
  return (
    <div className="kl" data-size="L">
      {head}
      <span className="kl-body kl-gap-4 kl-nets">
        <Well className="kl-net">
          <Glyph name={link ? signalIcon(link.bars) : "wifi-no-internet"} size={20} />
          <span className="kl-stack kl-gap-0">
            <span className="kd-w-title kl-cut">{words}</span>
            <span className="kd-w-caption">{link ? state : "Choose a network below"}</span>
          </span>
          {link ? <Chip accent>Connected</Chip> : null}
        </Well>
        {nearby?.state === "found" && others.length > 0 ? <Networks list={others} link={link} core={core} /> : null}
        {nearby?.state === "found" && others.length === 0 ? <span className="kd-w-label kl-net-say">No other networks in reach.</span> : null}
        {nearby && nearby.state !== "found" ? (
          <span className="kd-w-label kl-say kl-net-say">
            {nearby.state === "denied" ? "Windows shows the networks nearby only to apps with location access. You can turn it on, or use Windows’ own list." : "Windows found no networks."}
          </span>
        ) : null}
        {nearby ? null : <span className="kd-w-caption kl-say kl-net-say">Networks nearby can tell where a PC is, so Windows may ask about location first. Kaleo Dock keeps nothing of the list.</span>}
      </span>
      {nearby?.state === "found" ? (
        <span className="kl-between">
          <span className="kd-w-label kl-digits">{link ? `${speedText(locale, speedNow(link).down)} down${router === "–" ? "" : `, ${router} to the router`}` : ""}</span>
          <GlyphButton icon="refresh" label="Look again" onClick={look} />
        </span>
      ) : (
        <span className="kl-actions">
          {nearby?.state === "denied" ? (
            <TextButton
              onClick={() => {
                core.openSettings?.("location");
              }}
            >
              Location settings
            </TextButton>
          ) : (
            <TextButton onClick={look}>Show networks</TextButton>
          )}
          <TextButton onClick={choose}>Windows’ list</TextButton>
        </span>
      )}
    </div>
  );
}
