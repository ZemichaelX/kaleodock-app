import type { CalendarView, WidgetSize } from "../../ipc/bindings";
import type { Container, Docker, LocalCore } from "./core";
import { busiest, cpuText, imageText, nameOf, portsText, projectOf, useDocker } from "./docker";
import { sizeText } from "./files";
import { OpenApp } from "./OpenAppButton";
import { Bar, Chip, Head } from "./parts";

interface DockerWidgetProps {
  size: WidgetSize;
  calendar: CalendarView;
  core: Pick<LocalCore, "readDocker" | "apps">;
  /** For tests and the design shots. */
  docker?: Docker;
}

/** More than these and the pieces at S are too thin to count. */
const PIECES = 20;

function Row({ one, all, memory }: { one: Container; all: readonly Container[]; memory?: string | undefined }) {
  const name = nameOf(one, all);
  const ports = portsText(one.ports);
  return (
    <li className="kl-container" aria-label={[name, ports, imageText(one.image), one.running ? (one.cpu === null ? "" : `processor ${cpuText(one.cpu)}`) : "stopped", one.running && memory ? `memory ${memory}` : ""].filter(Boolean).join(", ")} title={ports === "" ? `${one.name}, ${one.image}` : `${one.name}, ${one.image}, ${ports}`}>
      <span className="kl-container-dot" data-on={one.running ? "" : undefined} />
      <span className="kl-container-name">
        <span className="kl-container-top">
          <span className={`kd-w-title kl-cut${one.running ? "" : " kl-quiet"}`}>{name}</span>
          {ports === "" ? null : <span className="kd-w-caption kl-cut">{ports}</span>}
        </span>
        <span className="kd-w-caption kl-cut">{imageText(one.image)}</span>
      </span>
      {one.running ? (
        <>
          <span className="kl-container-bar">
            <Bar share={(one.cpu ?? 0) / 100} />
          </span>
          <span className="kd-w-label kl-ink kl-digits kl-container-cpu">{cpuText(one.cpu)}</span>
          {memory === undefined ? null : <span className="kd-w-label kl-digits kl-container-memory">{memory}</span>}
        </>
      ) : (
        <span className="kd-w-label kl-container-off">Stopped</span>
      )}
    </li>
  );
}

/** Stopped ones are nobody's fault: the chip is only calm then. */
const Status = ({ up, children }: { up: boolean; children: string }) => (up ? <Chip state="ok">{children}</Chip> : <Chip>{children}</Chip>);

/** Docker containers (Figma 80:2422): how many run, and how hard each works. */
export function DockerWidget({ size, calendar, core, docker: fixed }: DockerWidgetProps) {
  const docker = useDocker(core, fixed);
  const all = docker?.containers;
  const running = all?.filter((one) => one.running).length ?? 0;

  if (!all || all.length === 0) {
    return (
      <div className="kl" data-size={size}>
        <Head icon="package" title={size === "S" ? "Docker" : "Docker containers"} />
        {docker ? (
          <>
            <span className="kd-w-label kl-say">
              {all ? "No containers yet." : size === "S" ? "Docker isn’t running." : "Docker isn’t running. Start it to see its containers here."}
            </span>
            {all ? null : (
              <span className="kl-foot">
                <OpenApp core={core.apps} wanted="docker" />
              </span>
            )}
          </>
        ) : null}
      </div>
    );
  }

  if (size === "S") {
    return (
      <div className="kl" data-size="S">
        <Head icon="package" title="Docker">
          <Status up={running > 0}>{running > 0 ? "Up" : "Off"}</Status>
        </Head>
        <span className="kl-container-count">
          <span className="kd-w-display-l kl-digits">{running}</span>
          <span className="kd-w-label">of {all.length} running</span>
        </span>
        {all.length > PIECES ? (
          <span className="kl-foot kl-stack kl-fill">
            <Bar share={running / all.length} />
          </span>
        ) : (
          <span className="kl-foot kl-pieces" aria-hidden="true">
            {all.map((one) => (
              <span key={one.id} data-on={one.running ? "" : undefined} />
            ))}
          </span>
        )}
      </div>
    );
  }

  if (size === "M") {
    return (
      <div className="kl" data-size="M">
        <Head icon="package" title="Docker">
          <Status up={running > 0}>{`${String(running)} of ${String(all.length)} running`}</Status>
        </Head>
        <ul className="kl-containers" aria-label="The busiest containers">
          {busiest(all, 3).map((one) => (
            <Row key={one.id} one={one} all={all} />
          ))}
        </ul>
      </div>
    );
  }

  return (
    <div className="kl" data-size="L">
      <Head icon="package" title={projectOf(all) ?? "Docker containers"}>
        <Status up={running > 0}>{`${String(running)} of ${String(all.length)} running`}</Status>
      </Head>
      <span className="kd-w-caption kl-container-heads" aria-hidden="true">
        <span>Container</span>
        <span>CPU</span>
        <span>Memory</span>
      </span>
      <ul className="kl-containers kl-scroll">
        {all.map((one) => (
          <Row key={one.id} one={one} all={all} memory={one.memory === null ? "" : sizeText(calendar.locale, one.memory)} />
        ))}
      </ul>
    </div>
  );
}
