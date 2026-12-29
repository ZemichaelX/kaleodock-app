import type { WidgetSize } from "../../ipc/bindings";
import type { LocalCore, Port } from "./core";
import { Chip, Head } from "./parts";
import { freePorts, fullName, usePorts } from "./ports";

interface PortsWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "ports">;
  /** For tests and the design shots. */
  ports?: readonly Port[];
}

const keyOf = ({ port, pid }: Port): string => `${String(port)} ${String(pid)}`;

/**
 * Port monitor (Figma 268:28375): which programs wait on which ports.
 * Windows' own are only counted, and no program is ended from here.
 */
export function PortsWidget({ size, core, ports: fixed }: PortsWidgetProps) {
  const all = usePorts(core, fixed);
  const ports = all?.filter(({ windows }) => !windows) ?? [];
  const own = (all?.length ?? 0) - ports.length;
  const none = all && ports.length === 0 ? <span className="kd-w-label kl-say">{size === "S" ? "Only Windows’ own are open." : "No program of yours waits on a port."}</span> : null;

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="plug-connect" title="Ports" />
        {all ? (
          <span className="kl-time">
            <span className="kd-w-display-l kl-digits">{ports.length}</span>
            <span className="kd-w-title kl-quiet">listening</span>
          </span>
        ) : null}
        {none}
        <span className="kl-foot kl-mono kl-ports-few" data-look="s">
          {ports.slice(0, ports.length > 4 ? 3 : 4).map((port) => (
            <span key={keyOf(port)}>{`:${String(port.port)}`}</span>
          ))}
          {ports.length > 4 ? <span>{`+${String(ports.length - 3)}`}</span> : null}
        </span>
      </div>
    );
  }

  const head = (
    <Head icon="plug-connect" title="Listening ports">
      {all ? <Chip>{`${String(ports.length)} open`}</Chip> : null}
    </Head>
  );

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        {head}
        {none}
        <span className="kl-scroll kl-ports" role="list">
          {ports.map((port) => (
            <span key={keyOf(port)} role="listitem" aria-label={`:${String(port.port)}, ${fullName(port)}`}>
              <span className="kl-mono" data-look="l">{`:${String(port.port)}`}</span>
              <span className="kd-w-label kl-cut" title={fullName(port)}>
                {fullName(port)}
              </span>
            </span>
          ))}
        </span>
      </div>
    );
  }

  const free = all ? freePorts(all) : [];
  return (
    <div className="kl kl-ports-l" data-size="L">
      {head}
      {none}
      <span className="kl-scroll kl-ports" role="list">
        {ports.map((port) => {
          const name = fullName(port);
          const number = String(port.port);
          return (
            <span key={keyOf(port)} role="listitem" aria-label={`:${number}, ${name}, PID ${String(port.pid)}`}>
              <span className="kl-mono" data-look="xl">{`:${number}`}</span>
              <span className="kl-stack">
                <span className="kd-w-title kl-cut" title={name}>
                  {name}
                </span>
                <span className="kd-w-caption">{`PID ${String(port.pid)}`}</span>
              </span>
            </span>
          );
        })}
      </span>
      <span className="kl-foot kd-w-caption">
        {[free.length > 0 ? `Common ports free: ${free.map((port) => `:${String(port)}`).join(", ")}` : null, own > 0 ? `Windows has ${String(own)} open` : null].filter((part) => part !== null).join(". ")}
      </span>
    </div>
  );
}
