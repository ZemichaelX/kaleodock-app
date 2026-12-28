import type { Group, ItemKey, Listed } from "./types";

// The bell's list as it was last answered, so that from the second opening
// on it stands there at once instead of quiet rows (KD-640). In this page's
// memory alone: never on the disk, never in the log, and gone with the page.
// Only a list Windows itself answered with access on is kept; what the user
// takes away in the list goes from here in the same moment, and all of it
// goes with an answer that says access is off.

let held: { groups: Group[]; at: number } | null = null;
/** What was dismissed: an answer made before that still has it. */
let dismissed = new Set<string>();
/** How often all of it was cleared: an answer asked for before then is older. */
let clears = 0;

const nameOf = (key: ItemKey) => `${key.from}.${String(key.id)}`;

/** Past this an age kept from then ("2 min") is no longer true. */
const AGES_HOLD_MS = 60_000;

/** What `keepLastList` wants to know of an ask: how many clears came before it. */
export const clearsSoFar = () => clears;

function keep(groups: Group[], at: number) {
  const left = groups
    .map((group) => ({ ...group, items: group.items.filter((item) => !dismissed.has(nameOf(item.key))) }))
    .filter((group) => group.items.length > 0);
  // Nothing left is not kept: "All caught up" is only ever Windows' answer.
  held = left.length > 0 ? { groups: left, at } : null;
}

/** Keeps an answer's list, asked for when `clearsSoFar()` was `asked`. */
export function keepLastList(answer: Listed, asked: number) {
  if (answer.access === "denied") {
    forgetLastList();
    return;
  }
  // Without Windows' part it is no list of the last time.
  if (answer.access === null || asked !== clears) return;
  // One that is truly gone needs no remembering.
  const there = new Set(answer.groups.flatMap((group) => group.items.map((item) => nameOf(item.key))));
  dismissed = new Set([...dismissed].filter((name) => there.has(name)));
  keep(answer.groups, Date.now());
}

/** These were dismissed. */
export function dismissedFromLastList(keys: ItemKey[]) {
  for (const key of keys) dismissed.add(nameOf(key));
  if (held) keep(held.groups, held.at);
}

/** All of it was cleared. */
export function clearedLastList() {
  clears += 1;
  held = null;
}

/** Access is off, or a test ends: nothing of it stays. */
export function forgetLastList() {
  held = null;
  dismissed = new Set();
}

/** The list of the last time, or null. Ages that no longer hold are left out. */
export function lastList(): Group[] | null {
  if (!held) return null;
  if (Date.now() - held.at < AGES_HOLD_MS) return held.groups;
  return held.groups.map((group) => ({ ...group, items: group.items.map((item) => ({ ...item, age: "" })) }));
}
