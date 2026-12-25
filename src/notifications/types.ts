import type { IconName } from "../design/icons";
import type { SceneName } from "../ipc/bindings";

// What the notification list and the toast draw, as the core gives it
// (crates/core/src/notifications.rs keeps the same shapes).

/** What one of Kaleo's own notifications is about. */
export type Source = "timer" | "focus" | "shelf" | "moment" | "trial" | "alarm";

/** Which notification a line is: one of Kaleo's or one of Windows'. */
export type ItemKey = { from: "kaleo"; id: number } | { from: "windows"; id: number };

export interface Item {
  key: ItemKey;
  title: string;
  body: string;
  /** "now", "2 min", "1 h", "3 d". */
  age: string;
}

/** An app's notifications, newest first. */
export interface Group {
  /** The app's name, or a Kaleo source's. */
  app: string;
  /** One of Kaleo's sources, or null for a Windows app. */
  source: Source | null;
  items: Item[];
}

export interface ListView {
  /**
   * Whether Windows lets Kaleo read its notifications. Null until Windows
   * has answered the list's first read: the list then shows Kaleo's own
   * and says nothing about access, on or off.
   */
  access: "allowed" | "denied" | null;
  /** Do Not Disturb is on: new ones wait in the list without a toast. */
  quiet: boolean;
  groups: Group[];
}

/**
 * One answer of the bell's list. `made` counts the answers in the order
 * the app made them: the page keeps the one with the highest count,
 * whichever order they reach it in.
 */
export interface Listed extends ListView {
  made: number;
}

/**
 * The bell on the tray (Figma "Tray notifications" 463:27308): nothing
 * new, so many of Kaleo's own since the list was last open, or Do Not
 * Disturb on.
 */
export type Bell = "none" | "doNotDisturb" | { unread: number };

/**
 * A timer, a Focus round or a break that ran out by itself (not stopped,
 * skipped or reset), as the page that saw it end tells the core, which
 * posts Kaleo's toast for it. `key` names the timer ("quick" for the
 * Island's own, "focus:4" for Focus widget 4's) and `endedAt` when it ran
 * out, ms since 1970: together they name one end, so the same end told by
 * two pages gets one toast.
 */
export interface SessionEnded {
  kind: "timer" | "focus" | "break";
  key: string;
  /** How long it ran for, in minutes. */
  minutes: number;
  endedAt: number;
}

/** One of a toast's buttons. */
export interface ToastAction {
  label: string;
  id: string;
}

/** One of Kaleo's own notifications, as its toast shows it. */
export interface Note {
  id: number;
  source: Source;
  title: string;
  body: string;
  /** When it was posted; for an alarm, when it was set for. */
  atMs: number;
  actions: ToastAction[];
  /**
   * Its toast has no time of its own and no close: it stays until what it
   * is about ends (an alarm that rings) or it is dismissed (alarms that
   * were missed).
   */
  stays: boolean;
  /**
   * A second question in the same toast, under a hairline: its own title,
   * line and buttons. Left out of every other toast.
   */
  more?: { title: string; body: string; actions: ToastAction[] } | null;
  /** The Scene it is about, whose icon it shows. Left out of every other toast. */
  scene?: SceneName | null;
  /** Alarms that were missed, each with what it is called (may be empty) and when it was set for. */
  rows: { label: string; atMs: number }[];
  /** Windows' regional format, and whether its clock is a 12 hour one. */
  locale: string;
  hour12: boolean;
}

/** The Kitset icon that stands for each of Kaleo's sources. */
export const SOURCE_ICON: Record<Source, IconName> = {
  timer: "timer",
  focus: "target",
  shelf: "folder",
  moment: "lightning",
  trial: "key",
  alarm: "alarm",
};

/** The Kitset icon that stands for each Scene in a toast about it. */
export const SCENE_ICON: Record<SceneName, IconName> = {
  focus: "target",
  game: "gamepad",
  stream: "broadcast",
  chill: "coffee",
  night: "moon",
  code: "braces",
  create: "palette",
};

/** The words that head a source's toast. */
export const SOURCE_NAME: Record<Source, string> = {
  timer: "Timer",
  focus: "Focus",
  shelf: "File shelf",
  moment: "Smart moments",
  trial: "Kaleo Dock",
  alarm: "Alarm",
};

/** One line of the Notifications widget (crates/core/src/notifications.rs, WidgetRow). */
export interface WidgetRow {
  /** What to send back to clear it. */
  key: ItemKey;
  /** The app's name, or a Kaleo source's. */
  app: string;
  /** One of Kaleo's sources, or null for a Windows app. */
  source: Source | null;
  /** What the app's own icon is read by; empty for Kaleo's own and for an app without an id. */
  appId: string;
  title: string;
  body: string;
  /** When it was posted, ms since 1970. */
  atMs: number;
}

/** The Notifications widget, as its faces draw it. */
export interface WidgetView {
  access: "allowed" | "denied";
  /** Do Not Disturb is on. */
  quiet: boolean;
  /** When Do Not Disturb ends by itself, where Kaleo knows; else null. */
  quietUntilMs: number | null;
  /** Every notification that waits, newest first. */
  rows: WidgetRow[];
}
