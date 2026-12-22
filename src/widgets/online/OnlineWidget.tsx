import type { CalendarView, WidgetKind, WidgetSize, WidgetView } from "../../ipc/bindings";
import type { OnlineCore } from "./core";
import { GithubChecks } from "./GithubChecks";
import { GithubPulls } from "./GithubPulls";
import { GithubStars } from "./GithubStars";
import { GithubStreak } from "./GithubStreak";
import { prune } from "./store";
import "./online.css";

export interface OnlineWidgetProps {
  id: number;
  kind: WidgetKind;
  size: WidgetSize;
  calendar: CalendarView;
  core: OnlineCore;
  /** For tests and the design shots: the time now. */
  now?: number;
}

/**
 * An online widget's face, by its kind. A kind that isn't drawn yet is
 * never offered (crates/core/src/online/kinds.rs).
 */
export function OnlineWidget({ kind, ...props }: OnlineWidgetProps) {
  switch (kind) {
    case "githubStreak":
      return <GithubStreak {...props} />;
    case "githubPulls":
      return <GithubPulls {...props} />;
    case "githubChecks":
      return <GithubChecks {...props} />;
    case "githubStars":
      return <GithubStars {...props} />;
    default:
      return null;
  }
}

/** Forgets what removed widgets kept (a repository). */
export function pruneOnline(items: readonly WidgetView[]): void {
  prune(items.map((item) => item.id));
}
