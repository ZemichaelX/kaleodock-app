import { useMemo, useState } from "react";
import { Icon } from "../../design/Icon";
import { apart } from "../apart";
import { localesOf } from "../../tray/clock";
import { FeedEditor, Start, troubles } from "./FeedParts";
import type { FeedProps } from "./FeedParts";
import { markRead, silent, since, useFeeds } from "./feeds";
import type { FeedStory } from "./feeds";
import { Chip, Head, Quiet } from "./parts";
import { missing, plural, stale } from "./words";
import { useMinute } from "../useMinute";

/** RSS feed (Figma 331:36136): new posts from the sites the user follows. */
export function RssWidget({ id, size, calendar, core, takeKeyboard, now: fixed }: FeedProps) {
  const { following, change, reading, stories, fresh, count } = useFeeds(id, core, null);
  const [editing, setEditing] = useState(false);
  const now = useMinute(fixed);
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const edit = () => {
    setEditing(true);
  };

  if (editing) {
    return (
      <FeedEditor
        head={<span className="kd-w-label">{size === "S" ? "Feeds" : "Your feeds"}</span>}
        size={size}
        section="top"
        following={following}
        change={change}
        health={troubles(reading?.value?.feeds)}
        core={core}
        onDone={() => {
          setEditing(false);
        }}
        takeKeyboard={takeKeyboard}
      />
    );
  }
  if (count === 0) {
    return (
      <Start
        size={size}
        icon="rss"
        head={size === "S" ? "Feeds" : "RSS feed"}
        title="Follow a blog or a site"
        words={[
          "New posts from sites you like.",
          "Paste the address of a blog or a site, and its new posts show here. It is read on this PC.",
        ]}
        button="Add a feed"
        onStart={edit}
      />
    );
  }

  const fine = `${String(fresh.length)} new`;
  const head = (
    <Head
      mark={<Icon name="rss" size={16} />}
      label={size === "S" ? "Feeds" : "RSS feed"}
      name="RSS feed"
      opens="Change your feeds"
      onOpen={edit}
    >
      {size !== "S" &&
        reading?.value &&
        (fresh.length > 0 ? (
          <Chip accent>{fine}</Chip>
        ) : (
          <Chip>All read</Chip>
        ))}
    </Head>
  );
  if (!reading?.value) {
    return (
      <Quiet size={size} head={head}>
        {reading === null || reading.health === "waiting" ? "Reading your feeds" : missing("Your feeds", reading)}
      </Quiet>
    );
  }
  const feeds = `${String(count)} ${plural(count, "feed")}`;
  const old = stale(reading, now);
  if (size === "S") {
    return (
      <div className="kd-on" data-size={size}>
        {head}
        <span className="kd-on-beside kd-on-base">
          <span className="kd-w-display-l">{fresh.length}</span>
          <span className="kd-w-title kd-on-quiet">new</span>
        </span>
        <span className="kd-w-caption kd-on-quiet kd-on-last">{old ?? silent(reading.value.feeds, "feed") ?? `From ${feeds} you follow`}</span>
      </div>
    );
  }

  const read = (links: string[]) => {
    change((kept) => markRead(kept, links));
  };
  const shown = size === "L" ? stories : (fresh.length > 0 ? fresh : stories).slice(0, 2);
  const said = (story: FeedStory) => {
    const from = story.at === null ? apart(story.source) : `${apart(story.source)}, ${since(story.at, now, locales, true)}`;
    return `${fresh.includes(story) ? "New. " : ""}${story.title}. ${from}`;
  };
  const row = (story: FeedStory) => (
    <button
      key={story.link}
      type="button"
      className="kd-on-story"
      title={story.title}
      aria-label={said(story)}
      onClick={() => {
        core.open(story.link);
        read([story.link]);
      }}
    >
      <span className="kd-on-new" data-on={fresh.includes(story) ? "" : undefined} />
      <span className="kd-on-row-text">
        <span className="kd-w-label kd-on-clip kd-on-ink" dir="auto">{story.title}</span>
        <span className="kd-on-story-foot">
          <span className="kd-w-caption kd-on-clip" dir="auto">{story.source}</span>
          {story.at !== null && <span className="kd-w-caption">{since(story.at, now, locales)}</span>}
        </span>
      </span>
    </button>
  );
  const more = fresh.length - Math.min(fresh.length, 2);
  return (
    <div className="kd-on" data-size={size}>
      {head}
      {shown.length === 0 ? (
        <span className="kd-w-label kd-on-wrap">Nothing posted yet.</span>
      ) : (
        <div className="kd-on-stories" data-size={size}>
          {shown.map(row)}
        </div>
      )}
      {size === "M" ? (
        <span className="kd-w-caption kd-on-quiet kd-on-last">
          {old ?? silent(reading.value.feeds, "feed") ?? (more > 0 ? `${String(more)} more from ${feeds}` : `From ${feeds}`)}
        </span>
      ) : (
        <div className="kd-on-foot kd-on-last">
          <span className="kd-w-caption kd-on-quiet kd-on-clip">
            {old ?? silent(reading.value.feeds, "feed") ?? feeds}
          </span>
          <button
            type="button"
            className="kd-wbtn kd-w-title"
            disabled={fresh.length === 0}
            onClick={() => {
              read(fresh.map((story) => story.link));
            }}
          >
            <Icon name="check" size={16} />
            Mark all read
          </button>
        </div>
      )}
    </div>
  );
}
