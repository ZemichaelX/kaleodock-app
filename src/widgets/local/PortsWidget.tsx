import { useState } from "react";
import type { WidgetSize } from "../../ipc/bindings";
import type { LocalCore, Port } from "./core";
import { Chip, ChipButton, GlyphButton, Head } from "./parts";
import { freePorts, fullName, isInside, usePorts } from "./ports";
import { useAsk } from "./useAsk";

interface PortsWidgetProps {
  size: WidgetSize;
  core: Pick<LocalCore, "ports">;
  /** For tests and the design shots. */
  ports?: readonly Port[];
  asked?: string;
}

const keyOf = ({ port, pid }: Port): string => `${String(port)} ${String(pid)}`;

/**
 * Port monitor (Figma 268:28375): which programs wait on which ports.
 * Windows' own are only counted. A program is closed on a second press.
 */
export function PortsWidget({ size, core, ports: fixed, asked: fixedAsked }: PortsWidgetProps) {
  const all = usePorts(core, fixed);
  const [asked, ask] = useAsk(fixedAsked);
  const [refused, setRefused] = useState<string | null>(null);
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
            <span key={keyOf(port)} role="listitem">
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
  const stop = (port: Port) => {
    ask(null);
    void core.ports?.stop(port).then((gone) => {
      setRefused(gone ? null : fullName(port));
    });
  };
  return (
    <div className="kl kl-ports-l" data-size="L">
      {head}
      {none}
      <span className="kl-scroll kl-ports" role="list">
        {ports.map((port) => {
          const name = fullName(port);
          const number = String(port.port);
          return (
            <span key={keyOf(port)} role="listitem">
              <span className="kl-mono" data-look="xl">{`:${number}`}</span>
              <span className="kl-stack">
                <span className="kd-w-title kl-cut" title={name}>
                  {name}
                </span>
                <span className="kd-w-caption">{isInside(port) ? `Stop it in ${port.program}` : port.locked ? "Not yours to stop" : `PID ${String(port.pid)}`}</span>
              </span>
              {port.locked ? null : asked === keyOf(port) ? (
                <ChipButton
                  icon="close"
                  accent
                  label={`Stop ${name} on port ${number}`}
                  onClick={() => {
                    stop(port);
                  }}
                >
                  Stop it?
                </ChipButton>
              ) : (
                <GlyphButton
                  icon="close"
                  label={`Stop ${name} on port ${number}. Asks first`}
                  onClick={() => {
                    setRefused(null);
                    ask(keyOf(port));
                  }}
                />
              )}
            </span>
          );
        })}
      </span>
      <span className="kl-foot kl-stack kl-gap-4 kd-w-caption" role="status">
        <span>
          {[free.length > 0 ? `Common ports free: ${free.map((port) => `:${String(port)}`).join(", ")}` : null, own > 0 ? `Windows has ${String(own)} open` : null].filter((part) => part !== null).join(". ")}
        </span>
        <span>{refused === null ? "Stop asks first, then closes the process." : `Windows didn’t let ${refused} be stopped.`}</span>
      </span>
    </div>
  );
}
