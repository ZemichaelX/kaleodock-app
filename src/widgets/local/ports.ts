// What listens on this PC's ports, for Port monitor and Dev servers.
import { useState } from "react";
import type { LocalCore, Port } from "./core";
import { useReading } from "../useReading";
import { DAY, HOUR, MINUTE, spanText } from "./when";

const nothing = () => Promise.resolve(null);
const both = () => null;

export const usePorts = (core: Pick<LocalCore, "ports">, fixed: readonly Port[] | undefined): readonly Port[] | null =>
  useReading<null, readonly Port[]>(core.ports?.read ?? nothing, null, both, fixed);

/** Where dev servers are looked for, and the port a debugger of Node waits on. */
export const FROM = 3000;
export const UPTO = 9000;

/** Each port once: Docker and WSL can both answer for the same one. */
export const devServers = (ports: readonly Port[]): readonly Port[] =>
  ports.filter(({ dev, port }, at) => dev && port >= FROM && port <= UPTO && ports.findIndex((one) => one.dev && one.port === port) === at);

/** Docker or WSL answers for what runs inside it: ending that would end all of it. */
export const isInside = ({ program }: Port): boolean => program === "Docker" || program === "WSL";

/** "next dev", or the program's name. */
export const nameOf = ({ runs, program }: Port): string => runs ?? program;

/** "node, next dev" */
export const fullName = ({ runs, program }: Port): string => (runs === null ? program : `${program}, ${runs}`);

/** "Just started", "48m", "2h 14m", "3 days". */
export function runningFor(since: number, now: number): string {
  const ms = now - since;
  if (ms < MINUTE) return "just started";
  if (ms < DAY) return spanText(ms);
  const days = Math.floor(ms / DAY);
  return days === 1 ? "1 day" : `${String(days)} days`;
}

/** Ports programs often want, for the line that says which are free. */
const COMMON = [3000, 5173, 8080, 8000, 5000, 4200];

export const freePorts = (ports: readonly Port[]): readonly number[] => COMMON.filter((port) => ports.every((one) => one.port !== port)).slice(0, 2);

export interface Stopped {
  port: Port;
  at: number;
}

/** A stopped server stays in the list this long. */
const REMEMBERED = HOUR;

/** The servers after a new reading: the ones that went are kept for a while, until something else is on their port. */
export function wentAway(before: readonly Port[], now: readonly Port[], stopped: readonly Stopped[], at: number): readonly Stopped[] {
  const taken = (port: Port) => now.some((one) => one.port === port.port);
  const fresh = before.filter((port) => !taken(port)).map((port) => ({ port, at }));
  return [...fresh, ...stopped.filter((one) => !taken(one.port) && fresh.every(({ port }) => port.port !== one.port.port) && at - one.at < REMEMBERED)];
}

/** The dev servers running, and the ones that stopped while the widget looked on. */
export function useDevServers(core: Pick<LocalCore, "ports">, fixed: { ports: readonly Port[]; stopped?: readonly Stopped[] } | undefined, now: number): { running: readonly Port[] | null; stopped: readonly Stopped[] } {
  const ports = usePorts(core, fixed?.ports);
  const [seen, setSeen] = useState<{ ports: readonly Port[] | null; stopped: readonly Stopped[] }>({ ports: null, stopped: fixed?.stopped ?? [] });
  if (ports !== seen.ports && ports !== null) {
    setSeen({ ports, stopped: seen.ports === null ? seen.stopped : wentAway(devServers(seen.ports), devServers(ports), seen.stopped, now) });
  }
  return { running: ports && devServers(ports), stopped: seen.stopped };
}
