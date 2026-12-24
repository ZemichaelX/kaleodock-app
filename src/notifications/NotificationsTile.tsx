import { Icon } from "../design/Icon";
import { Small } from "../dock/Small";
import type { Frame } from "../widgets/local/tiles";
import type { WidgetView } from "./types";
import { useNotifications } from "./widgetCore";
import type { NotificationsCore } from "./widgetCore";

/**
 * The Notifications widget's dock tile (Figma 332:37030): the bell, the
 * count and "new". The shell's frame draws the pill, its menu and its
 * press; the words use the dock sheet's own styles. It reads as the
 * widget does (widgetCore.ts), and imports none of the widget's faces. The
 * dock is never covered, so a press reads Windows again; with access off,
 * it opens Windows' own page.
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
  const { view, again } = useNotifications(core, fixed);
  const off = view?.access === "denied";
  const count = view?.rows.length ?? 0;
  const label = !view
    ? "Notifications"
    : off
      ? "Notifications, access is off. Open notification settings"
      : `Notifications, ${String(count)} new. Look again`;
  return frame({
    label,
    onPress: off ? core.openAccess : again,
    children: (
      <>
        <Icon name="bell" size={20} />
        {view === null ? null : off ? (
          <>
            <span className="dock-w-label">Access off</span>
            <Small forms={["Access off", "Off"]} />
          </>
        ) : (
          <>
            {/* The count is in the label's size here (332:37033), not the dock's large figure. */}
            <span className="dock-w-track">{count}</span>
            <span className="dock-w-label">new</span>
            <Small forms={[String(count)]} />
          </>
        )}
      </>
    ),
  });
}
