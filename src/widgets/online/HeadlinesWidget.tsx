import { useMemo, useState } from "react";
import { Icon } from "../../design/Icon";
import { apart } from "../apart";
import { localesOf } from "../../tray/clock";
import { FeedEditor, Start, troubles } from "./FeedParts";
import type { FeedProps } from "./FeedParts";
import { SECTIONS, silent, since, useFeeds } from "./feeds";
import type { FeedStory } from "./feeds";
import { Chip, Head, Quiet, Tabs } from "./parts";
import { missing, plural, stale } from "./words";
import { useMinute } from "../useMinute";

/**
 * Headlines (Figma 331:35372): the latest of the news sources the user
 * picks. The sections are L's; S and M show the first.
 */
export function HeadlinesWidget({ id, size, calendar, core, takeKeyboard, now: fixed }: FeedProps) {
  const [editing, setEditing] = useState(false);
  const { following, change, reading, stories, count } = useFeeds(id, core, size === "L" ? "picked" : "top");
  const now = useMinute(fixed);
  const locales = useMemo(() => localesOf(calendar.locale), [calendar.locale]);
  const here = size === "L" ? following.section : "top";
  const edit = () => {
    setEditing(true);
  };
  const tabs = (
    <Tabs
      label="Section"
      tabs={SECTIONS}
      picked={here}
      onPick={(picked) => {
        change((kept) => ({ ...kept, section: picked }));
      }}
    />
  );

  if (editing) {
    return (
      <FeedEditor
        key={here}
        head={size === "L" ? tabs : <span className="kd-w-label">{size === "S" ? "Sources" : "Your sources"}</span>}
        size={size}
        section={here}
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
  if (following.feeds.length === 0) {
    return (
      <Start
        size={size}
        icon="news"
        head="Headlines"
        title="Pick a news source"
        words={[
          "The latest from news you pick.",
          "Paste the address of a news site or its RSS feed, and its latest stories show here.",
        ]}
        button="Add a source"
        onStart={edit}
      />
    );
  }

  const head = (
    <Head
      mark={<Icon name="news" size={16} />}
      label={size === "S" ? "Top story" : "Headlines"}
      name="Headlines"
      opens="Change your sources"
      onOpen={edit}
    >
      {size === "M" && <Chip>Top stories</Chip>}
      {size === "L" && tabs}
    </Head>
  );
  if (count === 0) {
    return (
      <Quiet size={size} head={head}>
        No sources here yet. Press the heading to add one.
      </Quiet>
    );
  }
  if (!reading?.value) {
    return (
      <Quiet size={size} head={head}>
        {reading === null || reading.health === "waiting" ? "Reading the news" : missing("Your sources", reading)}
      </Quiet>
    );
  }
  const old = stale(reading, now);
  const byline = (story: FeedStory) =>
    story.at === null ? apart(story.source) : `${apart(story.source)}, ${since(story.at, now, locales, true)}`;
  const said = (story: FeedStory) => `${story.title}. ${byline(story)}`;
  const [first] = stories;
  if (!first) {
    return (
      <Quiet size={size} head={head}>
        No stories yet.
      </Quiet>
    );
  }
  const open = (story: FeedStory) => () => {
    core.open(story.link);
  };
  if (size === "S") {
    return (
      <div className="kd-on" data-size={size}>
        {head}
        <button type="button" className="kd-on-top" title={first.title} aria-label={said(first)} onClick={open(first)}>
          <span className="kd-w-title kd-on-lines" dir="auto">{first.title}</span>
          <span className="kd-on-story-foot kd-on-last">
            <span className="kd-w-caption kd-on-clip">{old ?? silent(reading.value.feeds, "source") ?? byline(first)}</span>
          </span>
        </button>
      </div>
    );
  }
  const more = stories.length - 2;
  const sources = `From ${String(count)} ${plural(count, "source")} you picked`;
  return (
    <div className="kd-on" data-size={size}>
      {head}
      <div className="kd-on-stories" data-size={size} data-plain="">
        {(size === "L" ? stories : stories.slice(0, 2)).map((story) => (
          <button key={story.link} type="button" className="kd-on-story" title={story.title} aria-label={said(story)} onClick={open(story)}>
            <span className="kd-on-row-text">
              <span className="kd-w-label kd-on-clip kd-on-ink" dir="auto">{story.title}</span>
              <span className="kd-w-caption kd-on-clip">{byline(story)}</span>
            </span>
          </button>
        ))}
      </div>
      <span className="kd-w-caption kd-on-quiet kd-on-clip kd-on-last">
        {old ??
          silent(reading.value.feeds, "source") ??
          (size === "M" && more > 0 ? `${String(more)} more in Top stories` : sources)}
      </span>
    </div>
  );
}
