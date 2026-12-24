import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Download, LocalCore } from "./core";
import { downloadWords, leftText, partText, percentOf, speedOf, useDownloads } from "./downloads";
import { Art } from "./GameArt";
import { STORES } from "./games";
import { OpenApp } from "./OpenAppButton";
import { Bar, Chip, Head, TextButton } from "./parts";

interface DownloadsWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "games" | "openStore" | "readDownloads" | "apps">;
  /** For tests and the design shots. */
  downloads?: readonly Download[];
}

/**
 * Download queue (Figma 248:20765): the games and updates the stores on
 * this PC are fetching, from the files they keep. Only a store can pause
 * its downloads, so the button opens them there.
 */
export function DownloadsWidget({ size, calendar, core, downloads: fixed }: DownloadsWidgetProps) {
  const downloads = useDownloads(core, fixed);
  const { locale } = calendar;
  const title = size === "L" ? "Download queue" : "Downloads";
  const first = downloads?.[0];

  if (!downloads || !first) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="download" title={title} />
        {downloads ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "No games are downloading." : "No games are downloading. Those from Steam show up here as they come in."}</span>
            <span className="kl-foot">
              <OpenApp core={core.apps} wanted="steam" />
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const percent = percentOf(first);
  const left = leftText(first);
  const speed = speedOf(locale, downloads);
  const state = percent === null ? null : first.paused ? "paused" : first.runs ? left : "queued";
  const share = (one: Download) => (one.wanted > 0 ? one.had / one.wanted : 0);

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="download" title={title} />
        {percent === null ? (
          <span className="kd-w-display-s kl-two-high">{downloadWords(locale, first)}</span>
        ) : (
          <span className="kl-time">
            <span className="kd-w-display-l kl-digits">{percent}</span>
            <span className="kd-w-title kl-quiet">%</span>
          </span>
        )}
        <span className="kl-foot kl-stack kl-download-foot">
          <Bar share={share(first)} />
          <span className="kl-ago kd-w-label">
            <span className="kl-cut">{state === null ? first.name : `${first.name},`}</span>
            {state === null ? null : <span>{` ${state}`}</span>}
          </span>
        </span>
      </div>
    );
  }

  if (size === "M") {
    const more = downloads.length - 1;
    return (
      <div className="kl" data-size="M">
        <Head icon="download" title={title}>
          {speed ? <span className="kd-w-label kl-digits">{speed}</span> : null}
        </Head>
        <span className="kl-download">
          <Art core={core} id={first.id} wide={48} high={48} />
          <span className="kl-stack">
            <span className="kl-between">
              <span className="kd-w-title kl-cut">{first.fresh ? first.name : `${first.name}, update`}</span>
              {percent === null ? null : <span className="kd-w-label kl-digits">{`${String(percent)}%`}</span>}
            </span>
            <Bar share={share(first)} />
            <span className="kd-w-caption kl-cut">{first.runs && left ? `${partText(locale, first)}, about ${left}` : downloadWords(locale, first)}</span>
          </span>
        </span>
        <span className="kd-w-label kl-foot">{more > 0 ? `${String(more)} more in the queue` : "Nothing else in the queue"}</span>
      </div>
    );
  }

  const store = STORES[first.store];
  return (
    <div className="kl" data-size="L">
      <Head icon="download" title={title}>
        {speed ? <Chip icon="download">{speed}</Chip> : null}
      </Head>
      <span className="kl-scroll kl-downloads" role="list">
        {downloads.map((one) => (
          <span key={one.id} role="listitem" className="kl-download" aria-label={`${one.name}, ${one.fresh ? "install" : "update"}. ${downloadWords(locale, one)}`}>
            <Art core={core} id={one.id} wide={44} high={44} />
            <span className="kl-stack">
              <span className="kl-between">
                <span className="kd-w-title kl-cut">{one.name}</span>
                <span className="kd-w-caption">{one.fresh ? "Install" : "Update"}</span>
              </span>
              <Bar share={share(one)} />
              <span className="kd-w-caption kl-cut">{downloadWords(locale, one)}</span>
            </span>
          </span>
        ))}
      </span>
      <TextButton
        wide
        icon="external-link"
        onClick={() => {
          core.openStore?.(first.store, true);
        }}
      >
        {`Open in ${store ?? "its store"}`}
      </TextButton>
    </div>
  );
}
