import { Icon } from "../design/Icon";
import type { Frame } from "../widgets/local/tiles";
import type { WidgetView } from "./types";
import { useNotifications } from "./widgetCore";
import type { NotificationsCore } from "./widgetCore";

/**
 * The Notifications widget's dock tile (Figma 332:37030): the bell, the
 * count and "new". The shell's frame draws the pill, its menu and its
 * press; the words use the dock sheet's own styles. It reads as the
 * widget does (widgetCore.ts), and imports none of the widget's faces.
 */
export function NotificationsTile({
  core,
  frame,
  view: fixed,
}: {
  core: NotificationsCore;
  frame: Frame;
  /** For tests and the design shots. */
  view?: WidgetView;
}) {
  const { view } = useNotifications(core, fixed);
  const off = view?.access === "denied";
  const count = view?.rows.length ?? 0;
  const label = view === null ? "Notifications" : off ? "Notifications, access is off" : `Notifications, ${String(count)} new`;
  return frame({
    label,
    children: (
      <>
        <Icon name="bell" size={20} />
        {view === null ? null : off ? (
          <span className="dock-w-label">Access off</span>
        ) : (
          <>
            {/* The count is in the label's size here (332:37033), not the dock's large figure. */}
            <span className="dock-w-track">{count}</span>
            <span className="dock-w-label">new</span>
          </>
        )}
      </>
    ),
  });
}
