import { useState } from "react";
import { Icon } from "../../design/Icon";
import type { WidgetSize } from "../../ipc/bindings";
import { Editor, Start } from "./FeedParts";
import { NO_SERVER, figure, lineOf, quality, useLatency } from "./latency";
import type { LatencyCore } from "./latency";
import { Figure, Stat } from "./obs";
import { Chip, Head, Quiet } from "./parts";
import { curvePath } from "./StarsWidget";
import { stale } from "./words";
import { useMinute } from "../useMinute";

/** Four bars, as many of them full as the line is good (Figma 247:20934). */
function Bars({ full }: { full: number }) {
  return (
    <svg className="kd-on-signal" width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      {[5, 8, 11, 14].map((height, at) => (
        <rect key={height} x={at * 4} y={14 - height} width="2" height={height} rx="0.75" data-off={at < full ? undefined : ""} />
      ))}
    </svg>
  );
}

/** Latency (Figma 247:21410): how long a server the user picked takes to answer. */
export function LatencyWidget({
  id,
  size,
  core,
  takeKeyboard,
  now: fixed,
}: {
  id: number;
  size: WidgetSize;
  core: LatencyCore;
  takeKeyboard: () => void;
  now?: number | undefined;
}) {
  const { host, change, reading } = useLatency(id, core);
  const [editing, setEditing] = useState(false);
  const now = useMinute(fixed);
  const edit = () => {
    setEditing(true);
  };
  const done = () => {
    setEditing(false);
  };

  if (editing) {
    const add = async (address: string): Promise<{ added: string } | { wrong: string }> => {
      const found = await core.find(address).catch(() => ({ result: "offline" }) as const);
      switch (found.result) {
        case "host":
          change(() => ({ host: found.host }));
          done();
          return { added: found.host };
        case "noAddress":
          return { wrong: "That is not a server's address." };
        case "notFound":
          return { wrong: "No server has that name." };
        case "silent":
          return { wrong: "It doesn't answer pings. Try another." };
        case "offline":
          return { wrong: "This PC is offline." };
      }
    };
    return (
      <Editor
        size={size}
        head={<span className="kd-w-label">{size === "S" ? "Server" : "Your server"}</span>}
        field="Address of a server"
        items={host === "" ? [] : [{ key: host, title: host, address: host }]}
        add={add}
        remove={() => {
          change(() => NO_SERVER);
        }}
        onDone={done}
        takeKeyboard={takeKeyboard}
      />
    );
  }
  if (host === "") {
    return (
      <Start
        size={size}
        icon="globe"
        head={size === "S" ? "Ping" : "Latency"}
        title="Pick a server"
        words={[
          "How fast a server answers.",
          "Paste the address of a game server or a site to see how fast it answers this PC.",
        ]}
        button="Add a server"
        onStart={edit}
      />
    );
  }

  const trend = reading?.value;
  const line = lineOf(trend?.samples ?? []);
  const { word, tone, bars } = quality(line);
  // An answer's time is the same whatever the clock says.
  const old = reading ? stale({ ...reading, clockWrong: false }, now) : null;
  const head = (
    <Head
      mark={<Icon name="globe" size={16} />}
      label={size === "S" ? "Ping" : `Latency, ${host}`}
      name={`Latency, ${host}`}
      opens="Change the server"
      onOpen={edit}
    >
      {size !== "S" &&
        trend &&
        (old ? (
          <Chip>{reading.health === "refused" ? "Not found" : reading.health === "offline" ? "Offline" : "Waiting"}</Chip>
        ) : (
          <Chip dot tone={tone}>
            {word}
          </Chip>
        ))}
    </Head>
  );
  if (!trend) {
    return (
      <Quiet size={size} head={head}>
        {reading?.health === "offline"
          ? "This PC is offline. Trying again soon."
          : reading?.health === "refused"
            ? `${host} not found. Trying again soon.`
            : `Asking ${host}`}
      </Quiet>
    );
  }
  const ping = <Figure value={figure(line.now)} {...(line.now !== null && { unit: "ms" })} big={size === "L"} />;
  if (size === "S") {
    return (
      <div className="kd-on" data-live="" data-size={size}>
        {head}
        {ping}
        <div className="kd-on-head kd-on-last" title={host}>
          <Bars full={old ? 0 : bars} />
          <span className="kd-w-label">{old ?? (line.answers.length === 0 ? "No answer" : host)}</span>
        </div>
      </div>
    );
  }
  const [width, height] = size === "M" ? [229, 40] : [310, 64];
  // A steady line stays flat: under 20 ms apart is no mountain.
  const { line: path, area } = curvePath(line.answers, width, height, 20);
  const chart = path !== "" && (
    <svg
      className="kd-on-curve"
      width={width}
      height={height}
      viewBox={`0 0 ${String(width)} ${String(height)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={`The last 5 minutes, at most ${figure(line.slowest)} ms`}
    >
      <path className="kd-on-curve-area" d={area} />
      <path className="kd-on-curve-line" d={path} />
    </svg>
  );
  const jitter = line.jitter === null ? "–" : `${String(line.jitter)} ms`;
  const loss = `${String(line.loss)}%`;
  if (size === "M") {
    return (
      <div className="kd-on" data-live="" data-size={size}>
        {head}
        <div className="kd-on-latency-m">
          {ping}
          {chart}
        </div>
        <div className="kd-on-foot kd-on-last">
          <span className="kd-w-label">{old ?? `Jitter ${jitter}`}</span>
          <span className="kd-w-label">{`Packet loss ${loss}`}</span>
        </div>
      </div>
    );
  }
  return (
    <div className="kd-on" data-live="" data-size={size}>
      {head}
      <div className="kd-on-stack">
        {ping}
        {chart}
        <div className="kd-on-stats">
          <Stat label="Jitter" value={jitter} />
          <Stat label="Loss" value={loss} />
          <Stat label="Slowest" value={line.slowest === null ? "–" : `${figure(line.slowest)} ms`} />
        </div>
      </div>
      <div className="kd-on-head kd-on-last">
        <Icon name="wifi" size={16} />
        <span className="kd-w-label">{old ?? trend.network ?? "This PC's network"}</span>
      </div>
    </div>
  );
}
