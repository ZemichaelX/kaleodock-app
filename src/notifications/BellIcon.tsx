import { Icon } from "../design/Icon";
import type { Bell } from "./types";
import "./bell.css";

// The inside of the tray's bell tile (Figma "Tray notifications"
// 463:27308): the bell, with a badge that counts Kaleo's own since the
// list was last open, or the bell struck through while Do Not Disturb is
// on. The tile itself (40 px, its hover and its backing while the list is
// open) is the tray's, as for its other tiles.

/** The badge's words: "3", or "9+" from nine up. */
export function badgeText(count: number): string {
  return count >= 9 ? "9+" : String(Math.max(1, Math.floor(count)));
}

/** What the tile says to a screen reader. */
export function bellLabel(bell: Bell): string {
  if (bell === "doNotDisturb") return "Notifications, Do not disturb is on";
  if (bell === "none") return "Notifications";
  return bell.unread === 1 ? "Notifications, 1 new" : `Notifications, ${String(bell.unread)} new`;
}

export function BellIcon({ bell }: { bell: Bell }) {
  const unread = typeof bell === "object" ? bell.unread : 0;
  return (
    <span className="bell-icon" data-bell={typeof bell === "object" ? "unread" : bell}>
      <Icon name={bell === "doNotDisturb" ? "bell-off" : "bell"} size={20} />
      {unread > 0 ? (
        <span className="bell-badge" aria-hidden="true">
          {badgeText(unread)}
        </span>
      ) : null}
    </span>
  );
}
