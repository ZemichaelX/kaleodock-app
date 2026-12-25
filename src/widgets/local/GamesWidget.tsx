import { off } from "../../focus";
import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Game, Games, LocalCore } from "./core";
import { Art } from "./GameArt";
import { STORES, gameWords, lengthOf, todayOf, useGames, useStart } from "./games";
import { OpenApp } from "./OpenAppButton";
import { GlyphButton, Head, TextButton } from "./parts";
import { useUnread } from "./unread";
import { MINUTE } from "./when";

interface GamesWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "games" | "openStore" | "unread" | "apps">;
  /** For tests and the design shots. */
  unread?: boolean;
  games?: Games;
  now?: number;
}

/**
 * Game library (Figma 248:19612): the games on this PC, the last played
 * first. A press on a game starts it, or brings it to the front if it runs.
 */
export function GamesWidget({ size, calendar, core, games: fixed, unread: fixedUnread, now: fixedNow }: GamesWidgetProps) {
  const { games, now } = useGames(core, fixed, fixedNow);
  const unread = useUnread(core, "games", games, fixedUnread);
  const [starting, start] = useStart(core, games?.playing ?? null);
  const title = size === "S" ? "Continue" : "Library";
  // The one that runs goes first, though the others may have been noted later.
  const all = games ? [...games.games].sort((a, b) => Number(b.id === games.playing) - Number(a.id === games.playing)) : [];
  const [first] = all;

  if (!games || !first) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="gamepad" title={title} />
        {games ? (
          <>
            <span className="kd-w-label kl-say">{size === "S" ? "No games on this PC yet." : "No games on this PC yet. Those from Steam, Epic Games, GOG and Xbox show up here."}</span>
            <span className="kl-foot">
              <OpenApp core={core.apps} wanted="store" short={size === "S"} />
            </span>
          </>
        ) : null}
      </div>
    );
  }

  const words = (game: Game) => gameWords(calendar.locale, games, game, now, starting === game.id, unread);
  const press = (game: Game) => ({
    "aria-label": `${games.playing === game.id ? "Go to" : "Play"} ${game.name}. ${words(game)}`,
    disabled: game.installing,
    ...off(starting === game.id, () => {
      start(game.id);
    }),
  });

  if (size === "S") {
    const today = todayOf(games, first.id, now);
    return (
      <div className="kl" data-size="S">
        <Head icon="gamepad" title={title} />
        <button type="button" className="kl-plain kl-game" {...press(first)}>
          <Art core={core} id={first.id} wide={130} high={58} />
          <span className="kl-stack kl-gap-0">
            <span className="kd-w-title kl-cut">{first.name}</span>
            {/* "Playing now" and the time together are too long here. */}
            <span className="kd-w-caption kl-cut">{today >= MINUTE && starting !== first.id ? `${lengthOf(today)} today` : words(first)}</span>
          </span>
        </button>
      </div>
    );
  }

  if (size === "M") {
    const shown = all.slice(0, 4);
    const recent = shown.every((game) => game.played !== null);
    return (
      <div className="kl" data-size="M">
        <Head icon="gamepad" title={title}>
          <span className="kd-w-label">{recent ? `${String(shown.length)} recent` : all.length === 1 ? "1 game" : `${String(all.length)} games`}</span>
        </Head>
        <span className="kl-games">
          {shown.map((game) => (
            <button key={game.id} type="button" className="kl-plain kl-stack" title={words(game)} {...press(game)}>
              <Art core={core} id={game.id} wide={72} high={67} />
              <span className="kd-w-caption kl-ink kl-two">{starting === game.id ? "Starting" : game.name}</span>
            </button>
          ))}
        </span>
      </div>
    );
  }

  const store = STORES[first.store];
  return (
    <div className="kl kl-library" data-size="L">
      <Head icon="gamepad" title={title}>
        {store ? (
          <TextButton
            onClick={() => {
              core.openStore?.(first.store, false);
            }}
          >
            {`Open ${store}`}
          </TextButton>
        ) : null}
      </Head>
      <span className="kl-body">
        <Art core={core} id={first.id} wide={310} high={96} />
        <span className="kl-between">
          <span className="kl-stack kl-gap-0">
            <span className="kd-w-title kl-cut">{first.name}</span>
            <span className="kd-w-label kl-cut" role="status">
              {words(first)}
            </span>
          </span>
          <GlyphButton
            icon="play"
            accent
            label={`${games.playing === first.id ? "Go to" : "Play"} ${first.name}`}
            disabled={first.installing}
            off={starting === first.id}
            onClick={() => {
              start(first.id);
            }}
          />
        </span>
        <span className="kl-stack kl-gap-8 kl-game-rows">
          {all.slice(1, 4).map((game) => (
            <button key={game.id} type="button" className="kl-plain" {...press(game)}>
              <Art core={core} id={game.id} wide={28} high={28} />
              <span className="kl-stack kl-gap-0">
                <span className="kd-w-label kl-ink kl-cut">{game.name}</span>
                <span className="kd-w-caption kl-cut">{words(game)}</span>
              </span>
            </button>
          ))}
        </span>
      </span>
    </div>
  );
}
