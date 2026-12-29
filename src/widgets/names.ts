import type { WidgetKind } from "../ipc/bindings";
import { LOCAL_NAMES, isLocal } from "./local/dock";
import type { LocalKind } from "./local/tiles";
import { ONLINE_NAMES, isOnline } from "./online/kinds";
import type { OnlineKind } from "./online/kinds";

/** What Narrator calls each kind, as the menus do (kaleo-core widgets.rs). */
const NAMES: Record<Exclude<WidgetKind, LocalKind | OnlineKind>, string> = {
  date: "Date",
  analogClock: "Analog clock",
  weekNumber: "Week number",
  memory: "Memory",
  cpu: "CPU",
  battery: "Battery",
  keepAwake: "Keep awake",
  recycleBin: "Recycle Bin",
  nowPlaying: "Now playing",
  focus: "Focus timer",
  weather: "Weather",
  stopwatch: "Stopwatch",
  nextEvent: "Next event",
};

export function nameOf(kind: WidgetKind): string {
  if (isLocal(kind)) return LOCAL_NAMES[kind];
  return isOnline(kind) ? ONLINE_NAMES[kind] : NAMES[kind];
}
