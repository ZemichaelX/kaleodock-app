import { Icon } from "../design/Icon";
import type { WidgetView } from "./types";

/**
 * The dock tile's inside (Figma 332:37030): the bell, the count and "new".
 * The dock draws the pill, its menu and its press; the words use the dock
 * sheet's own styles. Null: before the first answer.
 */
export function NotificationsDockTile({ view }: { view: WidgetView | null }) {
  const off = view?.access === "denied";
  return (
    <>
      <Icon name="bell" size={20} />
      {view === null ? null : off ? (
        <span className="dock-w-label">Access off</span>
      ) : (
        <>
          {/* The count is in the label's size here (332:37033), not the dock's large figure. */}
          <span className="dock-w-track">{view.rows.length}</span>
          <span className="dock-w-label">new</span>
        </>
      )}
    </>
  );
}
