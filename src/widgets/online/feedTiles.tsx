import { useMemo } from "react";
import { Icon } from "../../design/Icon";
import { Small } from "../../dock/Small";
import { localesOf } from "../../tray/clock";
import { NOTHING_SAVED, isSaved, since, useFeeds } from "./feeds";
import { useKept } from "./keep";
import { Figure } from "./tile";
import { useMinute } from "../useMinute";
import type { TileProps } from "./tile";

export function RssTile({ id, core, frame }: TileProps) {
  const { reading, fresh } = useFeeds(id, core.feeds, null);
  const count = reading?.value ? String(fresh.length) : null;
  return frame({
    label: count ? `RSS feed, ${count} new` : "RSS feed",
    children: (
      <>
        <Icon name="rss" size={20} />
        {count && <Figure value={count} unit="new" />}
      </>
    ),
  });
}

/** The latest story; a press opens it. */
export function HeadlinesTile({ id, calendar, core, frame, now: fixed }: TileProps) {
  const { stories } = useFeeds(id, core.feeds, "top");
  const now = useMinute(fixed);
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const [first] = stories;
  if (!first) return frame({ label: "Headlines", children: (
      <>
        <Icon name="news" size={20} />
        <Small forms={["News"]} />
      </>
    ),
  });
  return frame({
    label: `Top story: ${first.title}, ${first.source}`,
    onPress: () => {
      core.feeds.open(first.link);
    },
    children: (
      <>
        <Icon name="news" size={20} />
        <span className="dock-w-label kd-on-ink kd-on-dock-story">{first.title}</span>
        {first.at !== null && <span className="dock-w-label">{since(first.at, now, locales)}</span>}
        <Small forms={[first.source, "News"]} />
      </>
    ),
  });
}

export function ReadLaterTile({ id, frame }: TileProps) {
  const [{ links }] = useKept(id, isSaved, NOTHING_SAVED);
  const count = String(links.length);
  return frame({
    label: `Read later, ${count} saved`,
    children: (
      <>
        <Icon name="bookmark" size={20} />
        <Figure value={count} unit="saved" />
      </>
    ),
  });
}
