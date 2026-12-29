import { useMemo } from "react";
import { Small } from "../../dock/Small";
import { localesOf } from "../../tray/clock";
import { NOTHING_SAVED, isSaved, since, useFeeds } from "./feeds";
import { useKept } from "./keep";
import { Beside, Figure, TileIcon, labelled } from "./tile";
import { told } from "./words";
import { useMinute } from "../useMinute";
import type { TileProps } from "./tile";

export function RssTile({ id, core, frame, now: fixed }: TileProps) {
  const { reading, fresh, count: following } = useFeeds(id, core.feeds, null);
  const now = useMinute(fixed);
  const say = following === 0 ? { short: "No feed yet", long: "no feed yet", small: "None" } : told(reading, now);
  const count = reading?.value ? String(fresh.length) : null;
  return frame({
    label: labelled(count ? `RSS feed, ${count} new` : "RSS feed", say),
    children: (
      <>
        <TileIcon name="rss" />
        {count && <span className="dock-w-label kd-on-ink">{count}</span>}
        {count && <Small forms={[count]} />}
        {!count && <Figure say={say} />}
        {count && (say ? <Beside say={say} /> : <span className="dock-w-label">new</span>)}
      </>
    ),
  });
}

/** The latest story; a press opens it. */
export function HeadlinesTile({ id, calendar, core, frame, now: fixed }: TileProps) {
  const { stories, reading, count: following } = useFeeds(id, core.feeds, "top");
  const now = useMinute(fixed);
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const [first] = stories;
  const say = following === 0 ? { short: "No source yet", long: "no source yet", small: "None" } : told(reading, now);
  if (!first) {
    return frame({
      label: labelled("Headlines", say),
      children: (
        <>
          <TileIcon name="news" />
          {say ? <Figure say={say} /> : <Small forms={["News"]} />}
        </>
      ),
    });
  }
  return frame({
    label: labelled(`Top story: ${first.title}, ${first.source}`, say),
    onPress: () => {
      core.feeds.open(first.link);
    },
    children: (
      <>
        <TileIcon name="news" />
        <span className="dock-w-label kd-on-ink kd-on-dock-story" dir="auto">{first.title}</span>
        {say ? <Beside say={say} /> : first.at !== null && <span className="dock-w-label">{since(first.at, now, locales)}</span>}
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
        <TileIcon name="bookmark" />
        <span className="dock-w-label kd-on-ink">{count}</span>
        <span className="dock-w-label">saved</span>
        <Small forms={[count]} />
      </>
    ),
  });
}
