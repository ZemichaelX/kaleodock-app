import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import { apart } from "../apart";
import type { LocalCore, Port } from "./core";
import { agoText } from "./files";
import { Chip, GlyphButton, Head } from "./parts";
import { FROM, UPTO, nameOf, runningFor, useDevServers } from "./ports";
import type { Stopped } from "./ports";
import { useTick } from "./ticker";

interface DevServersWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "ports">;
  /** For tests and the design shots. */
  fixed?: { ports: readonly Port[]; stopped?: readonly Stopped[] };
  now?: number;
}

const RANGE = `Ports ${String(FROM)} to ${String(UPTO)}`;

/** A server: its port and what it runs, and a button that opens its page. */
function Server({ core, port, words, off }: { core: Pick<LocalCore, "ports">; port: Port; words: string | null; off?: boolean }) {
  const name = nameOf(port);
  return (
    <span className="kl-server" role="listitem" aria-label={[`:${String(port.port)}`, name, words].filter((part) => part !== null).join(", ")} data-off={off ? "" : undefined}>
      <span className="kl-server-dot" />
      <span className="kl-server-words">
        <span className="kl-server-name">
          <span className="kl-mono" data-look="l">{`:${String(port.port)}`}</span>
          <span className="kd-w-label kl-cut" title={name}>
            {name}
          </span>
        </span>
        {words === null ? null : <span className="kd-w-caption kl-cut">{words}</span>}
      </span>
      {port.kind === "web" && !off ? (
        <GlyphButton
          icon="link"
          label={`Open localhost:${String(port.port)}`}
          onClick={() => {
            core.ports?.open(port.port);
          }}
        />
      ) : null}
    </span>
  );
}

/**
 * Dev servers (Figma 80:812): what a developer left running on this PC, one
 * press from its page. It lists them: nothing is started or ended from here.
 */
export function DevServersWidget({ size, calendar, core, fixed, now: fixedNow }: DevServersWidgetProps) {
  const now = useTick("minute", fixedNow);
  const { running, stopped } = useDevServers(core, fixed, now);
  const count = running?.length ?? 0;
  const none = <span className="kd-w-label kl-say">{size === "S" ? RANGE : `Nothing is running. Servers on ports ${String(FROM)} to ${String(UPTO)} show up here.`}</span>;

  if (size === "S") {
    const [first] = running ?? [];
    return (
      <div className="kl" data-size="S">
        <Head icon="server" title="Dev servers" />
        {running ? (
          <span className="kl-foot kl-stack kl-gap-8">
            <span className="kl-time">
              <span className="kd-w-display-l kl-digits">{count}</span>
              <span className="kd-w-label">running</span>
            </span>
            {first ? (
              <span className="kl-server-one">
                <span className="kl-server-dot" />
                <span className="kl-mono" data-look="l">{`:${String(first.port)}`}</span>
                <span className="kd-w-label kl-cut" title={nameOf(first)}>
                  {nameOf(first)}
                </span>
              </span>
            ) : (
              none
            )}
          </span>
        ) : null}
      </div>
    );
  }

  const chip = running ? <Chip {...(count > 0 ? { state: "ok" as const } : {})}>{`${String(count)} running`}</Chip> : null;

  if (size === "M") {
    const more = count > 3 ? count - 2 : 0;
    return (
      <div className="kl" data-size="M">
        <Head icon="server" title="Dev servers">
          {chip}
        </Head>
        {running && count === 0 ? none : null}
        <span className="kl-servers" role="list">
          {running?.slice(0, more > 0 ? 2 : 3).map((port) => (
            <Server key={`${String(port.port)} ${String(port.pid)}`} core={core} port={port} words={null} />
          ))}
          {more > 0 ? <span className="kd-w-caption kl-server-more">{`+${String(more)} more`}</span> : null}
        </span>
      </div>
    );
  }

  return (
    <div className="kl kl-servers-l" data-size="L">
      <Head icon="server" title="Dev servers">
        {chip}
      </Head>
      {running && count === 0 && stopped.length === 0 ? none : null}
      <span className="kl-scroll kl-servers" role="list">
        {running?.map((port) => (
          <Server
            key={`${String(port.port)} ${String(port.pid)}`}
            core={core}
            port={port}
            words={[port.project === null || port.project === nameOf(port) ? null : apart(port.project), port.since === null ? null : runningFor(port.since, now)].filter((part) => part !== null).join(", ") || "on this PC"}
          />
        ))}
        {stopped.map(({ port, at }) => (
          <Server key={`${String(port.port)} off`} core={core} port={port} words={`stopped ${agoText(calendar, at, now).replace(/^Just/, "just")}`} off />
        ))}
      </span>
      <span className="kl-foot kd-w-caption">{RANGE}</span>
    </div>
  );
}
