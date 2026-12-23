// Git branch: the folder a widget follows, and how its state reads.
import type { LocalCore, Repo, Repos } from "./core";
import type { Store } from "./store";
import { useReading } from "../useReading";

export interface Followed {
  folder: string | null;
}

export const repoStore: Store<Followed> = {
  prefix: "kd.repo",
  fresh: () => ({ folder: null }),
  read: (value) => {
    const { folder } = (value ?? {}) as { folder?: unknown };
    return typeof folder === "string" && folder !== "" && !folder.includes("\n") ? { folder } : null;
  },
};

const nothing = () => Promise.resolve(null);
/** All widgets' folders in one reading, each once. */
const together = (a: string, b: string): string => [...new Set([...a.split("\n"), ...b.split("\n")])].filter((folder) => folder !== "").join("\n");

/** The repository a folder is in; undefined until it was read, null when it isn't in one. */
export function useRepo(core: Pick<LocalCore, "git">, folder: string | null, fixed: Repo | undefined): Repo | null | undefined {
  const all = useReading<string, Repos>((folder === null ? undefined : core.git?.read) ?? nothing, folder ?? "", together, undefined);
  return fixed ?? (folder === null ? undefined : all?.[folder]);
}

/** "2 ahead", "2 ahead, 3 behind", "Even with main"; null with nothing to compare with. */
export function apartText({ apart, base }: Repo): string | null {
  if (!apart || base === null) return null;
  const parts = [apart.ahead > 0 ? `${String(apart.ahead)} ahead` : "", apart.behind > 0 ? `${String(apart.behind)} behind` : ""].filter((part) => part !== "");
  return parts.length > 0 ? parts.join(", ") : `Even with ${base}`;
}

/** "From main, 2 ahead, 0 behind"; on the main branch itself "2 ahead of origin, 0 behind". */
export function fromText({ apart, base, branch, loose }: Repo): string {
  if (loose) return "Not on a branch";
  if (base === null) return "No other branch to compare with";
  // A branch isn't from its own copy.
  const own = base === "origin" || base === branch;
  if (!apart) return own ? `Too far from ${base} to count` : `From ${base}, too far to count`;
  const [ahead, behind] = [String(apart.ahead), String(apart.behind)];
  return own ? `${ahead} ahead of ${base}, ${behind} behind` : `From ${base}, ${ahead} ahead, ${behind} behind`;
}

/** "3 changed", "No changes"; null when they weren't counted. */
export const changedText = ({ changed }: Repo): string | null => (changed === null ? null : changed === 0 ? "No changes" : `${String(changed)} changed`);
