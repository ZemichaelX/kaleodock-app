import type { WidgetSize } from "../../ipc/bindings";
import type { LocalCore, Played, PlayedTrack } from "./core";
import { Glyph } from "./Glyph";
import { OpenApp } from "./OpenAppButton";
import { Chip, Head } from "./parts";
import { agoText, playedToday, usePlayed } from "./played";
import { useUnread } from "./unread";
import { Unread } from "./UnreadFace";
import { daysBetween, spanText } from "./when";

interface PlayedWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "readPlayed" | "playing" | "unread" | "apps">;
  /** For tests and the design shots. */
  unread?: boolean;
  played?: Played;
  now?: number;
}

function Art({ track, wide, high }: { track: PlayedTrack; wide: number; high: number }) {
  if (track.art) return <img className="kl-cover kl-cover-s" src={track.art} alt="" width={wide} height={high} />;
  return (
    <span className="kl-cover kl-cover-s" style={{ width: wide, height: high }}>
      <Glyph name="music" />
    </span>
  );
}

/**
 * Recently played (Figma 192:3275): the last tracks the user listened to
 * in any app that tells Windows, for half a minute at least. The one that
 * plays now isn't in the list.
 */
export function PlayedWidget({ size, core, played: fixed, unread: fixedUnread, now: fixedNow }: PlayedWidgetProps) {
  const { played, now } = usePlayed(core, fixed, fixedNow);
  const unread = useUnread(core, "played", played, fixedUnread);
  if (unread) return <Unread list="played" size={size} icon="rotate-left" title="Recently played" />;

  const tracks = played?.tracks ?? [];
  const [last] = tracks;
  const by = (track: PlayedTrack) => track.artist || track.app;
  const today = playedToday(played?.times ?? [], now);
  const total = today >= 60_000 ? `${spanText(today)} of listening today` : null;

  if (!last) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="rotate-left" title="Recently played" />
        <span className="kd-w-label kl-say">{played ? (size === "S" ? "Music shows up here when it ends." : "Music you listen to shows up here when it ends.") : ""}</span>
        {size === "L" && total ? <span className="kd-w-label">{total}</span> : null}
        {played ? (
          <span className="kl-foot">
            <OpenApp core={core.apps} wanted="music" short={size === "S"} />
          </span>
        ) : null}
      </div>
    );
  }

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="rotate-left" title="Recently played" />
        <Art track={last} wide={64} high={56} />
        <span className="kl-foot kl-stack kl-gap-0 kl-played-last">
          <span className="kd-w-title kl-cut">{last.title}</span>
          <span className="kl-ago kd-w-label">
            <span className="kl-cut">{`${by(last)},`}</span>
            <span>{` ${agoText(last.at, now)}`}</span>
          </span>
        </span>
      </div>
    );
  }

  const large = size === "L";
  const shown = tracks.slice(0, large ? 5 : 3);
  const allToday = shown.every((track) => daysBetween(track.at, now) === 0);
  return (
    <div className="kl" data-size={size}>
      <Head icon="rotate-left" title="Recently played">
        {large ? allToday ? <Chip icon="calendar">Today</Chip> : null : last.icon ? <img className="kl-app-icon" src={last.icon} alt={last.app} width={16} height={16} /> : null}
      </Head>
      <ul className="kl-played">
        {shown.map((track) => (
          <li key={`${track.title}\n${track.artist}`} aria-label={[track.title, by(track), agoText(track.at, now)].filter(Boolean).join(", ")}>
            <Art track={track} wide={large ? 36 : 28} high={large ? 36 : 28} />
            <span className={large ? "kl-stack kl-gap-4" : "kl-stack kl-gap-0"}>
              <span className={large ? "kd-w-title kl-cut" : "kd-w-label kl-ink kl-cut"}>{track.title}</span>
              <span className="kd-w-caption kl-cut">{by(track)}</span>
            </span>
            <span className="kd-w-label kl-digits">{agoText(track.at, now)}</span>
          </li>
        ))}
      </ul>
      {large && total ? <span className="kd-w-label kl-foot">{total}</span> : null}
    </div>
  );
}
