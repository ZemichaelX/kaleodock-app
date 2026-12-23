// Docker containers (Figma 80:2422): what the Docker engine on this PC runs.
import { useReading } from "../useReading";
import type { Container, Docker, LocalCore } from "./core";

type Core = Pick<LocalCore, "readDocker">;

const nothing = () => Promise.resolve(null);
const same = () => null;

/** Read with the other readings while it can be seen; the core asks the engine less often than that. */
export function useDocker(core: Core, fixed: Docker | undefined): Docker | null {
  return useReading<null, Docker>(core.readDocker ?? nothing, null, same, fixed);
}

/** "fieldnote compose" when all of them are one project's. */
export function projectOf(containers: readonly Container[]): string | null {
  const project = containers[0]?.project ?? null;
  return project !== null && containers.every((one) => one.project === project) ? `${project} compose` : null;
}

/** What a compose file calls it, unless another one here is called the same. */
export function nameOf(container: Container, all: readonly Container[]): string {
  const { service, name } = container;
  if (service === null) return name === "" ? container.id.slice(0, 12) : name;
  return all.some((other) => other !== container && (other.service === service || other.name === service)) ? name : service;
}

/** "node:22-alpine" of "ghcr.io/team/node:22-alpine@sha256:…"; one without a name has a short id. */
export function imageText(image: string): string {
  const id = /^sha256:([0-9a-f]{12})/.exec(image)?.[1];
  if (id !== undefined) return id;
  return image.replace(/@sha256:.*$/, "").replace(/^.*\/(?=.)/, "");
}

/** ":3000", the way an address ends. */
export const portsText = (ports: readonly number[]): string => ports.map((port) => `:${String(port)}`).join(" ");

/** "12%"; one that does next to nothing still shows that it is read. */
export const cpuText = (cpu: number | null): string => (cpu === null ? "" : `${String(Math.round(cpu))}%`);

/** The busiest running ones, in the list's own order, so that rows don't trade places at every reading. */
export function busiest(containers: readonly Container[], most: number): readonly Container[] {
  if (containers.length <= most) return containers;
  const rank = ({ running, cpu }: Container) => (running ? (cpu ?? 0) : -1);
  const top = new Set([...containers].sort((a, b) => rank(b) - rank(a)).slice(0, most));
  return containers.filter((one) => top.has(one));
}
